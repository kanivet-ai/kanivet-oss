package main

// Herdr's framed connection belongs to one viewer. Closing this transport
// detaches the viewer. It must not kill the terminal or replay user input.
import (
	"bufio"
	"context"
	"crypto/rand"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"github.com/gin-gonic/gin"
	"github.com/gorilla/websocket"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sync"
	"time"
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
	paths := []string{filepath.Join(home, ".local", "bin", "hc"), filepath.Join(filepath.Dir(exe), "..", "Resources", "herdr-core", "herdr-core")}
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

func spaces(v *gin.RouterGroup) {
	v.GET("/workspace/spaces", func(c *gin.Context) {
		s, result, _, err := connectSpace(c.Request.Context(), "terminal.list", gin.H{})
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		defer s.close()
		var data struct {
			Terminals []struct {
				Address, Cwd string
				Labels       map[string]string
			}
		}
		if json.Unmarshal(result, &data) != nil {
			c.JSON(502, gin.H{"error": "Invalid terminal list"})
			return
		}
		terminals := []gin.H{}
		for _, t := range data.Terminals {
			if !spaceAddress.MatchString(t.Address) {
				continue
			}
			name := t.Labels["kanivet.spaceName"]
			if name == "" {
				name = t.Labels["where"]
			}
			if name == "" {
				name = "Local"
			}
			terminals = append(terminals, gin.H{"address": t.Address, "space": name, "title": t.Labels["kanivet.title"], "cwd": t.Cwd, "program": t.Labels["kanivet.program"]})
		}
		c.JSON(200, gin.H{"terminals": terminals})
	})
	v.POST("/workspace/spaces", func(c *gin.Context) {
		var input struct{ Name string }
		if c.ShouldBindJSON(&input) != nil || input.Name == "" || len(input.Name) > 200 {
			c.JSON(400, gin.H{"error": "Enter a space name."})
			return
		}
		var id [16]byte
		if _, err := rand.Read(id[:]); err != nil {
			c.AbortWithStatus(500)
			return
		}
		key := fmt.Sprintf("%x", id)
		s, _, _, err := connectSpace(c.Request.Context(), "terminal.run", gin.H{"argv": []string{}, "cwd": nil, "on": nil, "keep": true, "no_parent": true, "wait": false, "labels": gin.H{"herdr.space": key, "herdr.tab": "tb" + key, "kanivet.space": key, "kanivet.spaceName": input.Name, "kanivet.program": "shell", "herdr.seen": "0", "where": input.Name + " / shell"}})
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		defer s.close()
		c.JSON(200, gin.H{"created": true})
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
