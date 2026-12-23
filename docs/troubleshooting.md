# Troubleshooting

If nothing here helps, look at `oxytone.log` in the [data folder](../README.md#privacy) and
[open an issue](../../../issues). The log can contain your username, so check it before you share it.

## Starting the app

| Problem | What to do |
|---|---|
| macOS says the app is damaged or cannot be opened | The app is not notarized. Run `xattr -dr com.apple.quarantine /Applications/Oxytone.app` |
| Linux: no window | Install a Vulkan driver, for example `mesa-vulkan-drivers` |
| Linux: crash with a Wayland error | Start it with `OXYTONE_X11=1 oxytone` |

## Logging in

| Problem | What to do |
|---|---|
| Port 8898 is busy | Close other programs that are logging in to Spotify and try again |
| Logging in takes up to a few minutes | Spotify is limiting requests. Oxytone keeps trying |
| `HTTP 403` for `rootlist` or `collection` after changing accounts | Versions before 0.3.0 could keep the previous account's name. Update; it corrects itself at the next start |

## Playing

| Problem | What to do |
|---|---|
| A song is skipped | Spotify refused it for your account or country. After several refusals in a row, playback stops |
| Every song is skipped | Log out and log in again |
| No sound after unplugging headphones | Oxytone moves to the default output. If it does not, choose one on the **Sound** page |
| High or Lossless is not used | They need Premium. Oxytone takes the best quality Spotify allows |
| The DJ does not answer | Spotify may not offer it for your account or country. Typed requests need the built-in engine |
| Nothing plays | Open **Settings**. It shows why the engine is not running |

## Searching

Playlists and podcasts in search come from Spotify's public API, which often limits this kind of app. When it
refuses, those sections are hidden. Try again in a minute.

## Soloist

| Problem | What to do |
|---|---|
| "Not paired" does not go away | Choose **Oxytone** in Spotify's devices list on another device in the same network |
| Oxytone is not in that list | Allow `soloist.exe` in Windows Firewall for private networks |
| The build has expired | Download Soloist again, or switch to the built-in engine |
