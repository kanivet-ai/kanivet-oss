# Resource list tab context menu

## Findings before editing

The target is Electron `dd6e982`. Read `ResourceList.tsx`, `common/TabContextMenu.tsx`, `TabContextMenu.css`, `useTabManagement.ts`, `resourceListTabSlice.ts` and the Radix tabs and roving-focus packages in the pinned renderer fixture.

- The context menu has four close actions, a separator and four split actions. The previous Rune version offered a pin toggle, two close actions and two split actions. Pinning belongs on the active preview and double-click.
- The menu applies to the clicked tab’s family within one pane. Other panes and families survive. Electron maps Up and Down to a horizontal split, and Left and Right to a vertical split. All four entries stay present. The displayed shortcuts are hints. Their global mappings are separate from the tab trigger.
- Electron handles the context event on the trigger. Its sibling pin and close buttons have distinct hit areas and labels. The previous Rune version nested both inside the trigger. Centered detail and log tabs need the same menu as list tabs. The bottom dock has a separate menu.
- Radix activates the horizontal tab under keyboard focus. Left and Right wrap, Home and Page Up select the first tab, End and Page Down select the last, and modifiers bypass the arrow handling. Escape or an outside press dismisses the menu.

## Test order

Use the in-memory pods and logs fixtures, with no live service. Check the click paths for all close and split entries, background dismiss and Escape. Check right-click against inactive tabs and ensure other panes remain intact. Exercise keyboard movement, pin and close target boundaries. Verify the centered log and detail menus independently. Pair the resource-list context split with the isolated Electron pane journey.

## Implementation

- `src/native/workspace/tab_menu.rs` renders the eight entries with matching order, shortcut text, separator and 200-point width. The menu inherits a 1.4 line height from the Electron body. The 13-point labels and 5-point vertical padding give a 28.2-point row pitch. The staged reference menu measured about 247 points high.
- The menu binds to the right-clicked tab and rechecks the pane when an entry is invoked. List, topology, comparison and image tabs share the resource family. Centered details and centered log streams each have their own family. The bottom dock keeps its own menu.
- Left and Right cycle within the strip. Home, End, Page Up and Page Down follow the rendered order. Enter and Space activate the focused tab. The selected tab is a Tab stop. Pin and close keep separate labels and hit areas. The active preview uses a 20-point pin target and each tab has a 16-point close target.
- Each split action calls the same pane function as the corresponding toolbar button. A secondary pane stays open when a parked page remains after closing its last resource list.

## Evidence and bounds

The isolated Electron `tabmenu` route confirmed all three actions. Right-clicking the Pods trigger displayed eight entries. Split Right opened the second pane, and closing it returned to one pane. Rune passed all three transitions at both 1440 × 900 and 900 × 560. The corresponding Rune keys are `active-list` with a secondary press, `tab-split-right` and `list-1-close-pane`.

The five native tests in `view::center::tab_menu::tests` exercise all four closure actions against an inactive tab and verify that another pane keeps its watch. They also cover all four split entries, Escape, outside dismissal, keyboard movement, independent pin and close targets, centered detail closure and multiple centered log streams. One test checks keyboard order between Pods, Topology, Compare and an in-memory image page. It also checks that closing other tabs preserves a parked comparison in a secondary pane, and that closing the comparison removes the now-empty pane. The two desktop sizes cover resource tab keyboard and split behavior. The remaining cases use the 1440 × 900 fixture.

The fixture does not establish native OS shortcut routing, screen-reader announcements, drag behavior on a physical trackpad or session behavior against a live backend. The centered detail view still relies on the identity and watch of its source list. This menu does not add detached multi-detail storage.
