# Testing beta.41 on a real PC

Fixes from beta.40's testing, and detailed bug reports. Commands are for fish.

## 1. The window

1. Click a game in the list. **Should see** its row tinted with an orange bar on the left, and its
   name easy to read in both Light and Dark.
2. On a game's page, **should see** a large **On** or **Off**. Turn it off and on with Steam open:
   **should see** "Turns off when Steam closes" (or on). Halo, if set to CachyPlay in Steam's
   Compatibility menu, shows a note about that menu instead of a switch.
3. Main buttons (Save to file, Apply, Switch) are filled orange; others look like Plasma's.
4. Setup › Gamescope: click options. **Should see** the chosen one stay highlighted.
5. Press ↓ repeatedly in the game list. **Should see** it move from Needs you into Library and on.
6. Press Ctrl+Q. **Should see** CachyPlay quit.
7. Settings › Appearance: Dark, then System. **Should see** your desktop's own scheme come back.
8. Settings › General: turn on the tray, then **Keep CachyPlay running in the tray when I close
   the window**. Close the window. **Should see** a notice once, and the tray icon. Click the tray
   icon: **should see** the window come to the front (Wayland).
9. Update available pill: after installing an update, **should see** it go.

## 2. Proton stays put

1. Open Halo. **Should see** it still on GE-Proton11-14 (the Proton it last ran on), not moved.
2. Switch it to another Proton, then **Undo**. **Should see** GE-Proton11-14 back.
3. History: **should see** "Ran on X (the start before was on Y)" for any start whose Proton changed
   without a switch, and "Started on kernel …" when the kernel changed.

## 3. History notes

1. Open a start in History, type in **What did you see?**, press Enter. **Should see** a "You wrote
   a note" pill on it.
2. At the bottom, add "Removed the high-res texture DLC" under **Changed something yourself?**.
   **Should see** it in the list as "You changed: …" with a Remove button.

## 4. Detailed bug report

1. Halo › Report a problem. **Should see** three boxes: Proton log (ticked), other games' names and
   monitor models (not ticked). Save.
2. Open the zip. **Should see** `05-for-nvidia.md`, `06-for-cachyos.md`, `07-for-the-developer.md`,
   `08-for-github.md` next to `00-summary.md`.
3. In `00-summary.md`, near the end, **should see**:
   - **Hardware and driver**: RTX 5090 (Blackwell), VBIOS, 32 GB, power limit, clocks, PCIe link,
     "NVIDIA driver 580…, open kernel module", GSP firmware, nvidia_drm.modeset/fbdev, graphics
     boot options, CPU and memory, LACT line if you use it.
   - **Screens and desktop**: 4 screens with refresh rates (DP-5 480 Hz main), variable refresh,
     HDR, Plasma and KWin versions.
   - **What the game ran on**: Proton build, DXVK/VKD3D versions (after a start with Proton's log),
     Steam client build, the settings the game received, kernel.
   - **The driver's own messages around the crashes**: the Xid 109 and GSP lines.
4. Search the whole zip for things that must not be there:

   ```fish
   cd (mktemp -d); unzip -q ~/Desktop/cachyplay-bug-1240440-*.zip
   grep -rniE "darrtah|GPU-[0-9a-f]{8}|serial|$USER" . | grep -v "<serial>\|<id>"
   cat /etc/machine-id | xargs -I{} grep -rl {} .
   ```

   **Should see** nothing printed (send anything that is).
5. Back in the dialog, **Copy the part for: NVIDIA** and paste it into a text editor. **Should see**
   the GPU, driver, kernel, screens, Xid lines and the nvidia-bug-report.sh reminder.
6. Halo's Overview: **should see** "A known NVIDIA driver problem on RTX 50 cards" with the
   fewer-or-slower-screens test first.
