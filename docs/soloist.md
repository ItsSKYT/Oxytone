# Using Spotify Soloist

Soloist is Spotify's own player without a window. Oxytone does not need it: the built-in engine is the default.

Choose Soloist if you want to **move playback between Oxytone and your phone**. In return you give up the
equalizer, effects, output choice, local files and typed DJ requests, which need the built-in engine.

Soloist needs Spotify Premium and your own API key. Spotify does not allow sharing either the program or the key,
so Oxytone does not include them.

## Set up

1. Log in at [developer.spotify.com](https://developer.spotify.com/documentation/soloist/tutorials/getting-started) and create a **Soloist API key**.
2. Download Soloist for your system from the [downloads page](https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates).
3. Put the program in this folder, or anywhere else if you choose the file yourself in Settings:

   | System | Folder |
   |---|---|
   | Windows | `%LOCALAPPDATA%\oxytone\soloist\` |
   | Linux | `~/.cache/oxytone/soloist/` |
   | macOS | `~/Library/Caches/oxytone/soloist/`, then run `xattr -d com.apple.quarantine soloist` in it |

4. In Oxytone, open **Settings**, set **Playback engine** to **Soloist**, paste the key and press **Save and restart the player**.
5. Pair once: open Spotify on a phone or computer in the same network, open the devices list and choose **Oxytone**.

## Good to know

- Each Soloist download works for 90 days. Oxytone tells you when to get a new one.
- Settings has a size limit for Soloist's own cache (300 MB to 5 GB). It does not make songs available offline.
- Coming from the older version called Rustify? Pair again, because the device has a new name.
- What has and has not been tested with a real phone is listed in [protocol verification](protocol-verification.md).
