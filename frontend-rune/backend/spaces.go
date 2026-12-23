package main

// Herdr's framed connection belongs to one viewer. Closing this transport
// detaches the viewer. It must not kill the terminal or replay user input.
import (
	"bufio"
	"bytes"
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"time"
	"unicode/utf8"

	"github.com/gin-gonic/gin"
	"github.com/gorilla/websocket"
)

type spaceClient struct {
	cmd   *exec.Cmd
	input io.WriteCloser
	out   *bufio.Reader
	mu    sync.Mutex
}

func spaceProgram() string {
	if p, err := exec.LookPath("hc"); err == nil && filepath.IsAbs(p) {
		return p
	}
	home, _ := os.UserHomeDir()
	exe, _ := os.Executable()
	paths := []string{filepath.Join(home, ".local", "bin", "hc"), "/opt/homebrew/bin/hc", "/usr/local/bin/hc", filepath.Join(filepath.Dir(exe), "..", "Resources", "herdr-core", "herdr-core")}
	if runtime.GOOS == "darwin" {
		paths = append(paths, "/Applications/Kanivet.app/Contents/Resources/herdr-core/herdr-core")
	}
	for _, p := range paths {
		if st, err := os.Stat(p); err == nil && st.Mode().IsRegular() && st.Mode().Perm()&0111 != 0 {
			return p
		}
	}
	return ""
}
func (s *spaceClient) close() {
	_ = s.cmd.Process.Kill()
	_ = s.input.Close()
	_ = s.cmd.Wait()
}
func (s *spaceClient) write(ch uint32, kind byte, data []byte) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	var header [9]byte
	binary.LittleEndian.PutUint32(header[:4], ch)
	header[4] = kind
	binary.LittleEndian.PutUint32(header[5:], uint32(len(data)))
	if _, err := s.input.Write(header[:]); err != nil {
		return err
	}
	_, err := s.input.Write(data)
	return err
}
func (s *spaceClient) read() (uint32, byte, []byte, error) {
	var header [9]byte
	if _, err := io.ReadFull(s.out, header[:]); err != nil {
		return 0, 0, nil, err
	}
	n := binary.LittleEndian.Uint32(header[5:])
	if n > 16<<20 {
		return 0, 0, nil, errors.New("oversized Herdr frame")
	}
	body := make([]byte, n)
	_, err := io.ReadFull(s.out, body)
	return binary.LittleEndian.Uint32(header[:4]), header[4], body, err
}
func connectSpace(ctx context.Context, method string, params gin.H) (*spaceClient, json.RawMessage, map[uint32][]byte, error) {
	path := spaceProgram()
	if path == "" {
		return nil, nil, nil, errors.New("Install Herdr Core or Kanivet to open Spaces.")
	}
	cmd := exec.CommandContext(ctx, path, "connect")
	in, err := cmd.StdinPipe()
	if err != nil {
		return nil, nil, nil, err
	}
	out, err := cmd.StdoutPipe()
	if err != nil {
		return nil, nil, nil, err
	}
	if err = cmd.Start(); err != nil {
		return nil, nil, nil, err
	}
	s := &spaceClient{cmd: cmd, input: in, out: bufio.NewReaderSize(out, 65536)}
	ok := false
	timer := time.AfterFunc(15*time.Second, func() { _ = cmd.Process.Kill() })
	defer func() {
		timer.Stop()
		if !ok {
			s.close()
		}
	}()
	hello := gin.H{"jsonrpc": "2.0", "id": 0, "method": "hello", "params": gin.H{"framed": true}}
	if err = json.NewEncoder(in).Encode(hello); err != nil {
		return nil, nil, nil, err
	}
	line, err := s.out.ReadSlice('\n')
	var ack struct{ Result struct{ Framed bool } }
	if err != nil || json.Unmarshal(line, &ack) != nil || !ack.Result.Framed {
		return nil, nil, nil, errors.New("Herdr did not accept a framed connection.")
	}
	request, _ := json.Marshal(gin.H{"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
	if err = s.write(0, 0, request); err != nil {
		return nil, nil, nil, err
	}
	early := map[uint32][]byte{}
	size := 0
	for {
		ch, kind, data, e := s.read()
		if e != nil {
			return nil, nil, nil, e
		}
		if ch != 0 {
			size += len(data)
			if size > 16<<20 || len(early) > 32 {
				return nil, nil, nil, errors.New("Too much output before attach.")
			}
			if kind == 0 {
				early[ch] = append(early[ch], data...)
			}
			continue
		}
		var result struct {
			ID     int
			Result json.RawMessage
			Error  *struct{ Message string }
		}
		if json.Unmarshal(data, &result) != nil || result.ID != 1 {
			continue
		}
		if result.Error != nil {
			return nil, nil, nil, errors.New(result.Error.Message)
		}
		ok = true
		return s, result.Result, early, nil
	}
}

var spaceAddress = regexp.MustCompile("^(?:[a-zA-Z0-9_.-]+/)?t[a-z0-9]+$")

// The launcher allowlist follows frontend/public/herdrPrograms.json. Never
// accept command names, arguments, or shell source from a client.
type spaceLauncher struct {
	ID   string   `json:"id"`
	Name string   `json:"name"`
	Argv []string `json:"-"`
}

var spaceLaunchers = []spaceLauncher{
	{"claude", "Claude Code", []string{"claude"}},
	{"codex", "Codex", []string{"codex", "--no-daemon"}},
	{"pi", "Pi", []string{"pi"}},
	{"pig", "PiG", []string{"pig"}},
	{"opencode", "OpenCode", []string{"opencode"}},
	{"cursor", "Cursor", []string{"agent"}},
	{"copilot", "Copilot", []string{"copilot"}},
	{"amp", "Amp", []string{"amp"}},
	{"grok", "Grok", []string{"grok"}},
	{"dsh-tui", "DeepSeek Harness", []string{"dsh-tui"}},
	{"goose", "goose", []string{"goose"}},
	{"antigravity", "Antigravity", []string{"agy"}},
	{"kimi", "Kimi", []string{"kimi"}},
	{"kiro", "Kiro", []string{"kiro-cli"}},
	{"hermes", "Hermes", []string{"hermes"}},
	{"qoder", "Qoder", []string{"qodercli"}},
	{"crush", "Crush", []string{"crush"}},
	{"gemini", "Gemini", []string{"gemini"}},
	{"omp", "oh-my-pi", []string{"omp"}},
}

func spaceRequest(ctx context.Context, method string, params gin.H) (json.RawMessage, error) {
	s, result, _, err := connectSpace(ctx, method, params)
	if err == nil {
		s.close()
	}
	return result, err
}

// Adapted from frontend/public/herdrShell.js and Herdr's remote_shell.rs
// (Apache-2.0, see NOTICE). Keep argv separate from the fixed shell source.
func spaceShell(probe bool, argv []string) []string {
	posix := `unalias -- "$1" 2>/dev/null; case $(command -v "$1") in /*) exec "$@" ;; *) "$@" ;; esac`
	fish := `if functions -q -- $argv[2]; $argv[2..]; else; exec $argv[2..]; end`
	if probe {
		posix = `for c; do unalias -- "$c" 2>/dev/null; command -v "$c" >/dev/null 2>&1 && printf 'kanivet-has:%s\n' "$c"; done; printf '\nkanivet-check-complete\n'`
		fish = `for c in $argv[2..]; type -q -- $c; and printf 'kanivet-has:%s\n' $c; end; printf '\nkanivet-check-complete\n'`
	}
	quote := func(s string) string { return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'" }
	script := `shell=${SHELL:-/bin/sh}
case "${shell##*/}" in
  fish) exec "$shell" -lic ` + quote(fish) + ` "$shell" "$@" ;;
  sh|bash|zsh|dash|ksh) exec "$shell" -lic ` + quote(posix) + ` "$shell" "$@" ;;
  *) exec sh -c ` + quote(posix) + ` sh "$@" ;;
esac`
	return append([]string{"sh", "-c", script, "sh"}, argv...)
}

func spacePrograms(ctx context.Context, machine any) ([]spaceLauncher, error) {
	var commands []string
	for _, l := range spaceLaunchers {
		commands = append(commands, l.Argv[0])
	}
	probe := func(argv []string, timeout int) (string, error) {
		result, err := spaceRequest(ctx, "machine.exec", gin.H{"on": machine, "argv": argv, "timeout": timeout})
		if err != nil {
			return "", err
		}
		var response struct {
			Code     *int
			TimedOut bool   `json:"timed_out"`
			Stdout   []byte // JSON base64
		}
		if json.Unmarshal(result, &response) != nil {
			return "", errors.New("Invalid agent check response.")
		}
		if response.TimedOut || response.Code == nil || *response.Code != 0 {
			return "", nil
		}
		return strings.ReplaceAll(string(response.Stdout), "\r\n", "\n"), nil
	}
	output, err := probe(spaceShell(true, commands), 12)
	if err != nil {
		return nil, err
	}
	available := map[string]bool{}
	if strings.Contains("\n"+output+"\n", "\nkanivet-check-complete\n") {
		for _, s := range strings.Split(output, "kanivet-has:")[1:] {
			if name, _, _ := strings.Cut(s, "\n"); name != "" {
				available[strings.TrimSpace(name)] = true
			}
		}
	} else {
		// The interactive startup file can hang, exit early or print a banner.
		// Fall back to the PATH captured by Core only if the probe was incomplete.
		fallback := append([]string{"sh", "-c", `for cmd do if command -v "$cmd" >/dev/null; then echo "$cmd"; fi; done; echo kanivet-check-complete`, "kanivet"}, commands...)
		output, err = probe(fallback, 5)
		if err != nil {
			return nil, err
		}
		if !strings.Contains("\n"+output+"\n", "\nkanivet-check-complete\n") {
			return nil, errors.New("Could not check installed agents.")
		}
		for _, name := range strings.Fields(output) {
			available[name] = true
		}
	}
	launchers := []spaceLauncher{}
	for _, l := range spaceLaunchers {
		if available[l.Argv[0]] {
			launchers = append(launchers, l)
		}
	}
	return launchers, nil
}

type spaceSession struct {
	Address, Cwd, Title, Name string
	Keep                      bool
	Argv                      []string
	Foreground                struct{ Name, Cwd string }
	Status                    json.RawMessage
	Labels                    map[string]string
}

func (t spaceSession) summary() gin.H {
	first := func(values ...string) string {
		for _, v := range values {
			if v != "" {
				return v
			}
		}
		return ""
	}
	machine := ""
	if prefix, _, ok := strings.Cut(t.Address, "/"); ok {
		machine = prefix
	}
	l := t.Labels
	where, _, _ := strings.Cut(l["where"], " / ")
	var status struct{ App, State string }
	if json.Unmarshal(t.Status, &status) != nil {
		_ = json.Unmarshal(t.Status, &status.State)
	}
	command := ""
	if len(t.Argv) > 0 && t.Argv[0] != "" {
		command = filepath.Base(t.Argv[0])
	}
	name := first(status.App, t.Foreground.Name, command)
	program := first(status.App, l["kanivet.program"], "shell")
	aliases := map[string]string{
		"claude-code": "claude", "cursor-agent": "cursor", "github-copilot": "copilot",
		"grok-build": "grok", "kimi-code": "kimi", "kimicodecli": "kimi", "oh-my-pi": "omp",
	}
	if id := aliases[name]; id != "" {
		program = id
	}
	for _, launcher := range spaceLaunchers {
		if launcher.ID == name || launcher.Argv[0] == name {
			program = launcher.ID
			break
		}
	}
	return gin.H{
		"address": t.Address, "machine": machine, "spaceId": first(l["herdr.space"], l["kanivet.space"], machine, "local"),
		"space": first(l["kanivet.spaceName"], where, machine, "Local"), "title": first(l["kanivet.title"], t.Title, t.Name, name, t.Address),
		"cwd": first(t.Foreground.Cwd, t.Cwd), "program": program, "status": status.State, "keep": t.Keep, "pinned": l["herdr.pinned"] != "",
	}
}

type spaceInput struct {
	Action, Address, Title, Name, SpaceID, Cwd, Machine, Program string
	Keep, Pinned                                                 *bool
}

var spaceMachine = regexp.MustCompile("^[a-zA-Z0-9_.-]{1,128}$")
var spaceMissingShell = regexp.MustCompile(`cannot start "?sh\b`)

func runSpace(ctx context.Context, input spaceInput) error {
	var id [16]byte
	if _, err := rand.Read(id[:]); err != nil {
		return err
	}
	key := fmt.Sprintf("%x", id)
	space := input.SpaceID
	if space == "" {
		space = key
	}
	var machine, cwd any
	if input.Machine != "" {
		machine = input.Machine
	}
	if input.Cwd != "" {
		cwd = input.Cwd
	} else if machine == nil {
		home, err := os.UserHomeDir()
		if err != nil {
			return err
		}
		cwd = home
	}
	keep := input.Keep == nil || *input.Keep
	labels := gin.H{"kanivet.space": space, "kanivet.spaceName": input.Name, "kanivet.program": input.Program, "herdr.seen": "0", "where": input.Name + " / " + input.Program}
	if keep {
		labels["herdr.space"] = space
		labels["herdr.tab"] = "tb" + key
	}
	argv := []string{}
	if input.Program != "shell" {
		for _, l := range spaceLaunchers {
			if l.ID == input.Program {
				argv = l.Argv
				break
			}
		}
		if len(argv) == 0 {
			return errors.New("Unknown program.")
		}
	}
	params := gin.H{"argv": argv, "cwd": cwd, "on": machine, "keep": keep, "no_parent": true, "wait": false, "labels": labels}
	if len(argv) > 0 && (runtime.GOOS != "windows" || machine != nil) {
		params["argv"] = spaceShell(false, argv)
		_, err := spaceRequest(ctx, "terminal.run", params)
		// Only retry if the wrapper itself could not be started.
		if err == nil || !spaceMissingShell.MatchString(err.Error()) {
			return err
		}
		params["argv"] = argv
	}
	_, err := spaceRequest(ctx, "terminal.run", params)
	return err
}

func spaces(v *gin.RouterGroup) {
	v.POST("/workspace/spaces/review", reviewSpace)
	v.GET("/workspace/spaces", func(c *gin.Context) {
		result, err := spaceRequest(c.Request.Context(), "terminal.list", gin.H{})
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		var data struct {
			Terminals []spaceSession
			Machines  []struct {
				Name, State string
			}
		}
		if json.Unmarshal(result, &data) != nil {
			c.JSON(502, gin.H{"error": "Invalid terminal list"})
			return
		}
		terminals := []gin.H{}
		for _, t := range data.Terminals {
			if spaceAddress.MatchString(t.Address) {
				terminals = append(terminals, t.summary())
			}
		}
		machines := []gin.H{}
		for _, m := range data.Machines {
			if spaceMachine.MatchString(m.Name) {
				machines = append(machines, gin.H{"name": m.Name, "state": m.State})
			}
		}
		c.JSON(200, gin.H{"terminals": terminals, "machines": machines})
	})
	v.GET("/workspace/spaces/programs", func(c *gin.Context) {
		var machine any
		if host := c.Query("machine"); host != "" {
			if !spaceMachine.MatchString(host) {
				c.JSON(400, gin.H{"error": "Invalid machine."})
				return
			}
			machine = host
		}
		programs, err := spacePrograms(c.Request.Context(), machine)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, gin.H{"programs": programs})
	})
	v.POST("/workspace/spaces", func(c *gin.Context) {
		var input spaceInput
		if c.ShouldBindJSON(&input) != nil {
			c.JSON(400, gin.H{"error": "Invalid space request."})
			return
		}
		ctx := c.Request.Context()
		var err error
		switch input.Action {
		case "", "run":
			input.Name = strings.TrimSpace(input.Name)
			if input.Name == "" || len([]rune(input.Name)) > 200 || len(input.SpaceID) > 256 || len(input.Cwd) > 4096 || (input.Machine != "" && !spaceMachine.MatchString(input.Machine)) {
				c.JSON(400, gin.H{"error": "Enter a valid space name, folder and machine."})
				return
			}
			if input.Program == "" {
				input.Program = "shell"
			}
			err = runSpace(ctx, input)
		case "pin", "keep", "rename":
			if !spaceAddress.MatchString(input.Address) {
				c.JSON(400, gin.H{"error": "Invalid terminal."})
				return
			}
			method := "terminal.label"
			params := gin.H{"terminal": input.Address}
			switch {
			case input.Action == "pin" && input.Pinned != nil:
				label := ""
				if *input.Pinned {
					label = "1"
				}
				params["labels"] = gin.H{"herdr.pinned": label}
			case input.Action == "rename" && len([]rune(input.Title)) <= 200:
				params["labels"] = gin.H{"kanivet.title": strings.TrimSpace(input.Title)}
			case input.Action == "keep" && input.Keep != nil:
				method = "terminal.keep"
				params["keep"] = *input.Keep
			default:
				c.JSON(400, gin.H{"error": "Invalid terminal change."})
				return
			}
			_, err = spaceRequest(ctx, method, params)
		default:
			c.JSON(400, gin.H{"error": "Unsupported space operation."})
			return
		}
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, gin.H{"created": input.Action == "" || input.Action == "run"})
	})
	v.GET("/ws/space", func(c *gin.Context) {
		terminal := c.Query("terminal")
		if !spaceAddress.MatchString(terminal) {
			c.AbortWithStatus(400)
			return
		}
		s, result, early, err := connectSpace(c.Request.Context(), "terminal.attach", gin.H{"terminal": terminal, "cols": 96, "rows": 26, "history": 3000, "display": gin.H{}})
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		defer s.close()
		var info struct{ Channel uint32 }
		if json.Unmarshal(result, &info) != nil || info.Channel == 0 {
			c.AbortWithStatus(502)
			return
		}
		ch := info.Channel
		upgrader := websocket.Upgrader{}
		socket, err := upgrader.Upgrade(c.Writer, c.Request, nil)
		if err != nil {
			return
		}
		defer socket.Close()
		socket.SetReadLimit(1 << 20)
		go func() {
			defer socket.Close()
			defer s.cmd.Process.Kill()
			for {
				kind, b, err := socket.ReadMessage()
				if err != nil {
					return
				}
				if kind == websocket.BinaryMessage {
					if s.write(ch, 0, b) != nil {
						return
					}
				} else {
					var sz struct {
						Type       string
						Cols, Rows uint16
					}
					if json.Unmarshal(b, &sz) != nil || sz.Type != "resize" || sz.Cols < 1 || sz.Rows < 1 || sz.Cols > 1000 || sz.Rows > 1000 {
						continue
					}
					var dims [4]byte
					binary.LittleEndian.PutUint16(dims[:], sz.Cols)
					binary.LittleEndian.PutUint16(dims[2:], sz.Rows)
					if s.write(ch, 3, dims[:]) != nil {
						return
					}
				}
			}
		}()
		deliver := func(b []byte) bool {
			if len(b) == 0 {
				return true
			}
			_ = socket.SetWriteDeadline(time.Now().Add(5 * time.Second))
			if socket.WriteMessage(websocket.BinaryMessage, b) != nil {
				return false
			}
			var credit [4]byte
			binary.LittleEndian.PutUint32(credit[:], uint32(len(b)))
			return s.write(ch, 1, credit[:]) == nil
		}
		if !deliver(early[ch]) {
			return
		}
		for {
			n, k, b, e := s.read()
			if e != nil || n == ch && k == 2 {
				return
			}
			if n == ch && k == 0 && !deliver(b) {
				return
			}
		}
	})
}

// Review a currently listed terminal's own checkout. Never accept a command,
// root directory, machine or revision expression from the renderer.
type spaceReview struct {
	Address, Cwd, Root, View, File, Commit, Group string
	Repository, Login                             string
	Pull                                          int64
}

var reviewCommit = regexp.MustCompile("^[0-9a-f]{40}([0-9a-f]{24})?$")

func reviewPath(path string) bool {
	if len(path) > 4096 || !utf8.ValidString(path) || strings.ContainsAny(path, "\x00\\:") {
		return false
	}
	for _, part := range strings.Split(path, "/") {
		if part == "" || part == ".." || part == "." || strings.EqualFold(part, ".git") {
			return false
		}
	}
	return true
}
func (r spaceReview) valid() bool {
	if !spaceAddress.MatchString(r.Address) || r.Cwd == "" || len(r.Cwd) > 8192 || len(r.Root) > 8192 {
		return false
	}
	switch r.View {
	case "github", "github-account", "github-pulls", "github-files":
		return r.validGitHub()
	case "working", "files", "history":
		return true
	case "commit":
		return reviewCommit.MatchString(r.Commit)
	case "file":
		return reviewPath(r.File)
	case "diff":
		if !reviewPath(r.File) {
			return false
		}
		switch r.Group {
		case "working", "staged", "untracked", "conflict":
			return true
		case "commit":
			return reviewCommit.MatchString(r.Commit)
		}
	}
	return false
}

func reviewSpace(c *gin.Context) {
	var r spaceReview
	if c.ShouldBindJSON(&r) != nil || !r.valid() {
		c.JSON(400, gin.H{"error": "Invalid repository review."})
		return
	}
	ctx, cancel := context.WithTimeout(c.Request.Context(), 27*time.Second)
	defer cancel()
	result, err := spaceRequest(ctx, "terminal.list", gin.H{})
	var data struct{ Terminals []spaceSession }
	if err != nil || json.Unmarshal(result, &data) != nil {
		c.JSON(502, gin.H{"error": "Refresh Spaces and check the connection to Herdr Core."})
		return
	}
	for _, t := range data.Terminals {
		if t.Address != r.Address {
			continue
		}
		info := t.summary()
		if info["cwd"] != r.Cwd {
			break
		}
		var machine any
		if host := info["machine"].(string); host != "" {
			if !spaceMachine.MatchString(host) {
				break
			}
			machine = host
		}
		reply, err := r.read(ctx, machine)
		if err != nil {
			c.JSON(422, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, reply)
		return
	}
	c.JSON(409, gin.H{"error": "The terminal or its folder has changed. Close this review and refresh Spaces."})
}

func (r spaceReview) read(ctx context.Context, machine any) (gin.H, error) {
	cwd := r.Cwd
	run := func(allowDiff bool, args ...string) (string, error) {
		argv := append([]string{"git", "--no-pager", "--no-optional-locks", "--literal-pathspecs", "--no-lazy-fetch", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "diff.external="}, args...)
		result, err := spaceRequest(ctx, "machine.exec", gin.H{"on": machine, "cwd": cwd, "timeout": 8, "argv": argv})
		if err != nil {
			return "", err
		}
		var status struct {
			Code      *int
			TimedOut  bool `json:"timed_out"`
			Truncated bool
			Stdout    []byte
		}
		if json.Unmarshal(result, &status) != nil || status.Code == nil || status.TimedOut {
			return "", errors.New("Git did not respond. Refresh to try again.")
		}
		if status.Truncated {
			return "", errors.New("Git output is too large to preview.")
		}
		if *status.Code != 0 && !(allowDiff && *status.Code == 1) {
			return "", errors.New("Git could not read this checkout. Check the project and refresh.")
		}
		if !utf8.Valid(status.Stdout) {
			return "", errors.New("Unsupported file encoding.")
		}
		return string(status.Stdout), nil
	}
	git := func(args ...string) (string, error) { return run(false, args...) }
	raw, err := git("rev-parse", "--show-toplevel")
	if err != nil {
		return nil, err
	}
	cwd = strings.TrimSuffix(strings.TrimSuffix(raw, "\n"), "\r")
	if cwd == "" || strings.ContainsAny(cwd, "\x00\r\n") || (r.Root != "" && r.Root != cwd) {
		return nil, errors.New("The checkout changed. Reopen this review.")
	}
	out := gin.H{"root": cwd}
	shared := []string{"--no-ext-diff", "--no-textconv", "--ignore-submodules=all", "--no-color", "--no-renames"}
	rev := append([]string{"show", "--format=", "--diff-merges=first-parent"}, shared...)
	rev = append(rev, r.Commit)
	var text string
	switch r.View {
	case "github", "github-account", "github-pulls", "github-files":
		if machine != nil {
			return nil, errors.New("GitHub review requires a local workspace.")
		}
		origin, err := git("config", "--local", "--no-includes", "--get-all", "remote.origin.url")
		if err != nil {
			return nil, errors.New("No local GitHub origin found.")
		}
		return r.github(ctx, githubOrigin(origin), out, githubRead)
	case "files", "working":
		text, err = git("status", "--porcelain=v1", "-bz", "--no-renames", "--untracked-files=all", "--ignore-submodules=all")
		if err != nil {
			return nil, err
		}
		out["status"] = text
		if r.View == "files" {
			out["tracked"], err = git("ls-files", "--cached", "-z")
		}
	case "history":
		out["history"], err = git("log", "-n", "50", "-z", "--format=%H%x00%s%x00%an%x00%as", "--")
	case "commit":
		out["commit"], err = git(append(rev, "--name-status", "-z", "--")...)
	case "file", "diff":
		if r.View == "file" || r.Group == "untracked" {
			args := []string{"ls-files", "--others", "--exclude-standard", "-z"}
			if r.View == "file" {
				args = append(args, "--cached")
			}
			paths, e := git(append(args, "--", r.File)...)
			if e != nil {
				return nil, e
			}
			ok := false
			for _, f := range strings.Split(paths, "\x00") {
				if f == r.File {
					ok = true
					break
				}
			}
			if !ok {
				return nil, errors.New("File unavailable. Refresh Files.")
			}
			if machine == nil {
				if r.View == "file" {
					out["address"], out["file"] = r.Address, r.File
				}
				return reviewLocalFile(cwd, r.File, r.View == "file", out)
			}
			text, err = run(true, "diff", "--no-index", "--no-color", "--no-ext-diff", "--no-textconv", "-U1000000", "--", "/dev/null", r.File)
		} else {
			args := append([]string{"diff"}, shared...)
			switch r.Group {
			case "commit":
				args = rev
			case "staged":
				args = append(args, "--cached")
			case "conflict":
				args = append(args, "--ours")
			}
			text, err = git(append(args, "-U1000000", "--", r.File)...)
		}
		if len(text) > 1500000 {
			out["notice"] = "This diff is too large to preview."
		} else {
			out["patch"] = text
		}
	}
	return out, err
}

// Resolve the whole name beneath the checkout, reject symlinks in every
// component, then verify the opened file still has the identity we inspected.
func reviewLocalFile(cwd, path string, allowImage bool, out gin.H) (gin.H, error) {
	root, err := os.OpenRoot(cwd)
	if err != nil {
		return nil, errors.New("The checkout is unavailable.")
	}
	defer root.Close()
	check := filepath.FromSlash(path)
	bad := errors.New("Only regular project files can be previewed.")
	var info os.FileInfo
	for part := check; part != "."; part = filepath.Dir(part) {
		st, e := root.Lstat(part)
		if e != nil || st.Mode()&os.ModeSymlink != 0 {
			return nil, bad
		}
		if part == check {
			info = st
		}
	}
	if info == nil || !info.Mode().IsRegular() {
		return nil, bad
	}
	out["size"] = info.Size()
	limit := int64(1500000)
	if allowImage {
		limit = 5 << 20
	}
	if info.Size() > limit {
		out["notice"] = "This file is too large to preview."
		return out, nil
	}
	f, err := root.Open(check)
	if err != nil {
		return nil, bad
	}
	defer f.Close()
	st, err := f.Stat()
	if err != nil || !os.SameFile(info, st) {
		return nil, errors.New("File changed. Refresh Files.")
	}
	buf, err := io.ReadAll(io.LimitReader(f, limit+1))
	if err != nil || int64(len(buf)) != info.Size() {
		return nil, errors.New("File changed. Refresh Files.")
	}
	reviewFileBytes(buf, allowImage, out)
	return out, nil
}

// Match frontend/public/review.js localPreview. No MIME guess from filenames,
// active content, external URL, image decoder or second file open on the server.
func reviewFileBytes(buf []byte, allowImage bool, out gin.H) {
	kind := ""
	if allowImage && len(buf) <= 5<<20 {
		switch {
		case bytes.HasPrefix(buf, []byte("\x89PNG\r\n\x1a\n")):
			kind = "png"
		case bytes.HasPrefix(buf, []byte("\xff\xd8\xff")):
			kind = "jpeg"
		case bytes.HasPrefix(buf, []byte("GIF87a")), bytes.HasPrefix(buf, []byte("GIF89a")):
			kind = "gif"
		case len(buf) >= 12 && string(buf[:4]) == "RIFF" && string(buf[8:12]) == "WEBP":
			kind = "webp"
		}
	}
	if kind != "" {
		out["image"] = "data:image/" + kind + ";base64," + base64.StdEncoding.EncodeToString(buf)
	} else if len(buf) > 1500000 {
		out["notice"] = "This file is too large to preview."
	} else if !utf8.Valid(buf) || bytes.IndexByte(buf, 0) != -1 {
		out["notice"] = "Binary file or unsupported encoding"
	} else {
		out["text"] = string(buf)
	}
}
