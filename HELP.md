# Kotha help

- [Bangla](#bangla)
- [English](#english)
- [Tapping fn on a Mac](#tapping-fn-on-a-mac)
- [What leaves your computer](#what-leaves-your-computer)
- [Files and models](#files-and-models)
- [When something goes wrong](#when-something-goes-wrong)
- [Windows and Linux notes](#windows-and-linux-notes)
- [Command line](#command-line)

## Bangla

The **বাংলা** page asks two things: how to write Bangla, and where it runs.

**On this device.** Kotha downloads the standard model. The other two are under **Advanced**. Bangla switches to a model when it is ready, and a download that was interrupted continues later.

| Name in Kotha | Model      | Download | English letters                |
| ------------- | ---------- | -------- | ------------------------------ |
| Standard      | Flex small | 891 MB   | By itself, without internet \* |
| Larger        | Flex full  | 1.4 GB   | By itself, without internet \* |
| Fastest       | SraVaani   | 540 MB   | Needs OpenAI or Gemini         |

\* You can let OpenAI or Gemini do it instead. Then the text goes there, but your voice stays on this device.

**Online.** One OpenAI key is enough: it hears your Bangla and writes the English letters. **Check** asks the service whether it accepts your key. Under **Advanced** you can choose Deepgram for hearing and Gemini for the letters. With Deepgram, your voice can be sent after you stop or while you talk, which is quicker.

If only the English letters fail, Kotha pastes your words in বাংলা script, so nothing is lost.

Model names, the Deepgram address and the time limit are on the Debug page. Turn that page on in **About**.

## English

The **English** page works the same way.

**On this device.** Choose Quick, Live or Most accurate. Every other model is under **Advanced**, by its real name.

**Online.** Deepgram hears you while you talk. If the connection is lost, the whole recording is sent once after you stop. OpenAI gets the recording after you stop. The keys are the same ones Bangla uses.

If something fails, the recording is kept on the **Home** page. **Transcribe again** gives it another try, with whatever you have chosen now.

**Clean up English with AI** is an extra shortcut (`⌥ ⇧ Space`, or `Ctrl+Shift+Space`) that sends the English text to an AI service before pasting. It is on the Debug page because it is not finished. It needs its own key, a model and instructions, and does nothing if one of them is missing.

## Tapping fn on a Mac

Turn on **Shortcuts → Tap fn to talk**. Tap twice for one language, three times for the other, and once to stop. **Swap** changes the order. The recording bar shows EN or BN.

If macOS also uses the fn key, Kotha warns you. In the Mac's Keyboard settings, set **Press 🌐 key to** to **Do Nothing**. Turn off double-tap fn in other dictation apps too, or both will record.

## What leaves your computer

| What you use                       | What is sent                                 | Where it goes                    |
| ---------------------------------- | -------------------------------------------- | -------------------------------- |
| English on this device             | Nothing                                      |                                  |
| Bangla on this device              | Nothing                                      |                                  |
| English letters by a service       | The Bangla text                              | OpenAI or Gemini                 |
| English or Bangla online, OpenAI   | Your recording, after you stop               | OpenAI                           |
| English or Bangla online, Deepgram | Your voice, while you talk or after you stop | Deepgram, or the address you set |
| Clean up English with AI           | The English text and your instructions       | The service you choose           |
| **Check** next to a key            | Only the key                                 | That service                     |
| Downloading a model                | A download request                           | Hugging Face or Handy's servers  |
| Checking for updates, once a day   | A request for the newest version number      | GitHub                           |
| Pressing **Update**                | A download request                           | GitHub                           |

- Kotha asks Deepgram not to keep your recordings or learn from them (`mip_opt_out`). This may change Deepgram's price.
- A Deepgram address must start with `https://`, unless it is on your own computer.
- With OpenAI and `gpt-6-luna` or `gpt-5.6-luna`, Kotha connects when a Bangla recording starts and sends only its fixed instructions. Your words follow later.
- Keys are saved in Kotha's settings file, not in the system keychain. Don't share `settings_store.json`.
- GitHub sees your internet address when Kotha checks for updates, and counts how often the version file is downloaded. Kotha adds nothing about you, your computer or your words. Turn off **About → Check for updates automatically** to stop the daily check.

## Updates

Open **About** and press **Check for updates**. Kotha also looks once a day, and shows **Update available** in the sidebar when there is a new version. Nothing is installed until you press **Update**. Then Kotha downloads the new version, checks that it really comes from Kotha, and restarts. Your settings, history, models and keys are kept.

- Kotha waits with the restart while you record, while it writes your text, and while a model downloads.
- **"Move Kotha to your Applications folder":** Kotha was opened from the downloaded disk image, which cannot be changed. Drag Kotha into Applications and open it there.
- **"Kotha could not replace itself":** the old version is still there and works. Press **Download** and install the new version yourself.
- **Portable Windows copies** cannot update themselves. Press **Download**, run the installer, and choose the same folder. Your `Data` folder is kept.

## Files and models

**About → App data folder** opens the folder with your settings, recordings and models:

- Mac: `~/Library/Application Support/rmn.kotha/`
- Windows: `%APPDATA%\rmn.kotha\`
- Linux: `~/.config/rmn.kotha/`

The portable Windows version keeps everything in a `Data` folder next to the program.

**Adding a model yourself.** Kotha can use compatible `.bin` and `.gguf` models. Put the file in the `models` folder, with its original name. Then open **English → Advanced → All English models** and press **Look again**. This also helps when the built-in download is blocked by a proxy.

**Coming from Handy?** Kotha has its own folder, so it does not find models that Handy downloaded. Download them again in Kotha, or copy them from Handy's `com.pais.handy` folder into Kotha's `models` folder.

## When something goes wrong

### macOS Secure Input

If shortcuts stop working on a Mac, another app may have turned on Secure Input, which blocks them. Leave any password field, finish password prompts in Terminal, or quit the app that is holding it. Kotha shows a warning when it notices this.

### Nothing is pasted on a Mac

Kotha needs the Accessibility permission to paste. If it is on but does not work, remove Kotha from that list in System Settings and add it again. This can happen after you replace the app.

### Bangla does not work online

- Press **Check** next to your key.
- Make sure your account has credit left.
- With Deepgram, change **Send your voice** to **After you stop**.
- The Debug page shows how long each step of the last Bangla recording took. It never shows your words.

### Linux: Kotha hears you but does not paste

Install a typing tool that fits your system:

| System      | Tools                           |
| ----------- | ------------------------------- |
| X11         | `xdotool` or `ydotool`          |
| Wayland     | `wtype`, `dotool` or `ydotool`  |
| KDE Wayland | `kwtype`, `dotool` or `ydotool` |

You can choose one in **General → Advanced**. `ydotool` and other tools that use `uinput` may need a running service and extra permissions.

### Linux: the recording bar stops Kotha from starting

Install GTK Layer Shell, or start Kotha without it:

```bash
KOTHA_NO_GTK_LAYER_SHELL=1 kotha
```

### Sending a log

**About → Log folder** opens the logs. Remove anything private before you share one, such as names, file paths and keys.

## Windows and Linux notes

- **Windows:** allow microphone access in the privacy settings. Windows may warn you because Kotha is not signed.
- **Linux:** on Wayland, pasting depends on your desktop and the tools above.

## Command line

Control Kotha while it is running:

```text
kotha --toggle-transcription
kotha --toggle-post-process
kotha --cancel
```

Start it differently:

```text
kotha --start-hidden
kotha --no-tray
kotha --debug
```

Transcribe a file with a model you already have. It must be a 16 kHz mono WAV:

```bash
kotha --list-models
kotha --transcribe-file recording.wav --model MODEL_ID
```

`kotha --help` lists everything else.
