# Testing beta.26 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. The engine tag

1. Open a few games you have installed and look next to each name.
2. **Should see:**
   - Halo Infinite: **Slipspace**
   - Halo: The Master Chief Collection: **Blam!** (not Unreal Engine)
   - A Unity game you've started at least once: **Unity** with its version, for example *Unity 6*
     or *Unity 2022.3*
   - An Unreal game: **Unreal Engine**
   - A Godot game: **Godot** with its version, for example *Godot 4.3*
   - Counter-Strike 2 or Dota 2: **Source 2**
   - A game CachyPlay doesn't recognise: no tag
3. Hover a tag, and move to it with Tab: the tooltip says which graphics options that engine reads,
   or that every spelling counts.
4. Check the tag in the light theme too (Settings › Appearance).

If a game shows the wrong engine or none, send its folder listing:

```fish
set game "Halo The Master Chief Collection"   # the game's folder name
ls ~/.local/share/Steam/steamapps/common/$game | head -40
```

## 2. Halo: The Master Chief Collection

1. If you have `-dx12` or similar in MCC's launch options, open its Settings tab.
2. **Should see:** no "does nothing and can be removed" note for it (CachyPlay doesn't know which
   options Blam! reads, so it doesn't claim any are ignored).

## 3. A Godot game's own options (if you have one)

1. Put `--rendering-driver opengl3` after `%command%` in the game's Steam launch options, start it,
   and play a minute.
2. **Should see** on its History tab: the start lists `--rendering-driver opengl3` as one option,
   not two.
3. Check the game really used it:

   ```fish
   ps -eo args | grep -i "rendering-driver" | grep -v grep
   ```

   **Should see** `--rendering-driver opengl3` while the game runs.
4. Remove the option from Steam afterwards.

## 4. Nothing else changed

1. Moon Sweepers (or another Unity game with the Direct3D 12 fix): start it from Steam.
   **Should see:** it still runs in Direct3D 12, as in beta.25 check 1.
2. Every other screen should look and behave as in beta.25.
