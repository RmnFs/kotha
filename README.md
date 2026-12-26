<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="public/brand/kotha-wordmark-dark.png">
    <img src="public/brand/kotha-wordmark.png" alt="Kotha" width="300">
  </picture>
</p>

<h3 align="center">Speak Bangla or English. Kotha types it for you, in any app.</h3>

<p align="center">
  <a href="https://github.com/RmnFs/kotha/releases/download/v1.1.0/Kotha_1.1.0_aarch64.dmg"><img src="https://img.shields.io/badge/Download_for_Mac-M1_or_newer-0b6b4c?style=for-the-badge" alt="Download for Mac, M1 or newer" height="36"></a>
  &nbsp;
  <a href="https://github.com/RmnFs/kotha/releases/download/v1.1.0/Kotha_1.1.0_x64-setup.exe"><img src="https://img.shields.io/badge/Download_for_Windows-64--bit-0b6b4c?style=for-the-badge" alt="Download for Windows, 64-bit" height="36"></a>
</p>

<p align="center">Your computer warns you the first time. <a href="#get-kotha">Here is how to open it.</a></p>

কথা (_kotha_) means talk. You talk, and Kotha writes it down where your cursor is.

You say:

> ওই ফিচারটা ডিপ্লয় করে দাও

Kotha types it the way people really text:

> oi feature ta deploy kore dao

Want বাংলা script instead? That is one click in the settings.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.png">
    <img src="docs/images/home.png" alt="Kotha's Home page, with how to start each language and a list of what was said before" width="720">
  </picture>
</p>

## What you get

- **Bangla in English letters or বাংলা script.** Mixing in English words is fine.
- **No internet needed.** Bangla and English can both run on your own computer, for free.
- **Online if you prefer.** Use your own OpenAI, Deepgram or Gemini key.
- **Works where you type.** Chat, email, documents, code: Kotha pastes into the app you are using.
- **Your words are kept.** Read, copy or play back what you said on the Home page.

## How to use it

1. Click where you want the text.
2. Hold the shortcut and talk.
3. Let go. The text appears.

|                  | Mac       | Windows and Linux |
| ---------------- | --------- | ----------------- |
| Speak in Bangla  | `⌥ ⇧ B`   | `Ctrl+Shift+B`    |
| Speak in English | `⌥ Space` | `Ctrl+Space`      |
| Cancel           | `Esc`     | `Esc`             |

You can change all of them. If you don't want to hold a key, choose **Press to start and stop**. On a Mac you can also tap **fn** twice for one language and three times for the other.

A recording can be up to 2 minutes in Bangla and 5 minutes in English.

## Your computer or online

You choose this for each language. Kotha never moves your voice online by itself.

|              | On your computer                   | Online                             |
| ------------ | ---------------------------------- | ---------------------------------- |
| **Bangla**   | Flex or SraVaani                   | OpenAI or Deepgram                 |
| **English**  | Canary, Parakeet, Whisper and more | OpenAI or Deepgram                 |
| **Price**    | Free                               | You pay the service, with your key |
| **Internet** | Only to download the model         | Always                             |

Flex writes English letters by itself. SraVaani and the online services need OpenAI or Gemini for that step. If it fails, you still get your words in বাংলা script.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/bangla-dark.png">
    <img src="docs/images/bangla.png" alt="The বাংলা page, which asks how to write Bangla and where it runs" width="720">
  </picture>
</p>

## Your privacy

- **On your computer:** your voice is not sent anywhere.
- **Online:** your voice goes to the service you chose, and nowhere else. If another service writes the English letters, it only gets the text.
- **Your keys** are saved in a plain settings file on your computer for now. Don't share that file.
- **Updates:** once a day, Kotha asks GitHub for the newest version number. GitHub sees your internet address, as with any website, but nothing about you or your words. You can turn this off in **About**.

[Everything that can leave your computer](HELP.md#what-leaves-your-computer) is listed in the help.

## Get Kotha

Download it from the [newest release](https://github.com/RmnFs/kotha/releases/latest). Kotha is free and does not pay Apple or Microsoft for a certificate, so your computer warns you the first time. Only download it from this page.

**Mac with an Apple chip (M1 or newer)**

1. Download the file that ends in `.dmg` and open it.
2. Drag Kotha into **Applications**, then open it from there.
3. macOS says it cannot check Kotha. Press **Done**.
4. Open **System Settings → Privacy & Security**, scroll down and press **Open Anyway**.
5. Kotha asks for the microphone, to hear you, and for Accessibility, to type for you. Allow both.

There is no version for Macs with an Intel chip yet.

**Windows (64-bit)**

1. Download the file that ends in `-setup.exe` and open it.
2. If Windows shows a blue warning, press **More info**, then **Run anyway**.
3. If Kotha does not hear you, allow the microphone in the Windows privacy settings.

When it starts, Kotha asks how you want to use Bangla and English. Running them on your own computer is free, but needs a download first: about 900 MB for Bangla.

After that, Kotha can update itself: open **About** and press **Check for updates**. Nothing is installed until you press **Update**.

### Build it yourself

```bash
git clone https://github.com/RmnFs/kotha.git
cd kotha
bun install
bun run tauri build
```

[BUILD.md](BUILD.md) says what you need to install first.

Kotha is made and used on a Mac. It can be built for Windows and Linux too, but those versions have not been tested yet.

## Help

[HELP.md](HELP.md) has answers for common problems, the models, custom models and the command line. If you find a bug, please [open an issue](https://github.com/RmnFs/kotha/issues). Pull requests are not open right now.

## Thanks

- Built with Indic-Transcribe-Flex from Bodhan AI / AI4Bharat
- [SraVaani 1.5](https://huggingface.co/rmnfs/kotha-bangla-sravaani) by ARTPARK-IISc
- [Handy](https://github.com/cjpais/Handy) by CJ Pais and contributors, the open-source app Kotha started from
- [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp), which runs the speech models, and ggml by Georgi Gerganov and contributors

Kotha is free and open source under the [MIT License](LICENSE).

<p align="center">
  <a href="https://github.com/RmnFs/kotha/releases/download/v1.1.0/Kotha_1.1.0_aarch64.dmg"><img src="https://img.shields.io/badge/Download_for_Mac-M1_or_newer-0b6b4c?style=for-the-badge" alt="Download for Mac, M1 or newer" height="36"></a>
  &nbsp;
  <a href="https://github.com/RmnFs/kotha/releases/download/v1.1.0/Kotha_1.1.0_x64-setup.exe"><img src="https://img.shields.io/badge/Download_for_Windows-64--bit-0b6b4c?style=for-the-badge" alt="Download for Windows, 64-bit" height="36"></a>
</p>

<p align="center">Your computer warns you the first time. <a href="#get-kotha">Here is how to open it.</a></p>
