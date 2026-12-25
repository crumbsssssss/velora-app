# Velora

All your AI chats on one endless canvas. Claude, Codex and many more work side by side, talk to each other, and ask before they change anything. Free, open source, and written in Rust.

## What it does

- **Canvas and chats.** Open as many chats as you like, on a canvas or one at a time in tabs. Sort them in folders.
- **AIs that talk to each other.** Connect two chats with a line, and they can write to each other. You see every message.
- **Helper agents.** Each one gets a card of its own with its task, its work and its report.
- **Checkpoints and teams.** Several chats meet at a checkpoint, and the next one goes on with their answers. Or pick a team, write one task, and three AIs work on it.
- **Your own teams.** Save chats with their wires as a team, and start it again with one click.
- **Search and group boxes.** Find a word in every chat with Ctrl+F. Put a box with a name around chats that belong together.
- **Send later.** A message waits until a time you pick, or until your limit resets.
- **Themes.** Twelve of them, six with wallpapers that move, like the snowy Christmas village. Or mix your own. The mascot has colours of its own.
- **Wires to widgets.** Wire a to-do list, a note or a countdown to a chat, and its AI can read and change it.
- **Live cards.** An AI shows its progress, a chart or a table on a card that changes while it works.
- **Split window.** Chats, agents and live cards side by side.
- **You decide.** File changes and commands of Claude and Codex wait for your yes, with the change shown. You can undo what an answer changed.
- **Live preview.** A website or game that an AI builds runs on the canvas next to the chat. Photos and videos get a card too.
- **Change the AI in the middle of a chat.** Or ask several AIs the same thing and keep the best answer.
- **Your own instructions and permissions.** Tell all AIs, or one of them, how to work, and pick for each chat how much it may do.
- **Vault and memory.** Notes as plain Markdown files, and a few lines that every chat knows.
- **Skills, plugins and connections.** From the lists of Anthropic and OpenAI, or from GitHub. You see what is inside before you add it.
- **Usage.** How full your Claude and Codex limits are, and when they start again.

## Install it

Windows only for now. Download `Velora-Canvas-Setup.exe` from the releases page and open it. The file is not signed, so Windows may warn you about an unknown app: click "More info", then "Run anyway". You can uninstall it in the Windows settings like any other app.

## What you need

At least one AI program, installed and signed in: [Claude Code](https://claude.com/claude-code), [Codex](https://openai.com/codex), or another one from the list in Settings. Velora uses the sign-ins you already have there and never asks for their passwords or keys.

Claude Code needs a paid Claude plan. With a free account, the card "Claude app" opens your message in Claude's own app, and you paste the answer back.

## Build it

With [Rust](https://rustup.rs) installed:

```
cargo run --release
```

`release.ps1` makes the setup for Windows. The code is written so it can also run on macOS and Linux, but nobody has tried that yet.

## Tests

```
cargo test
```

The tests use recorded and made-up answers. They never ask a real AI.

## Good to know

Velora is not made by, connected to or approved by Anthropic, OpenAI or the makers of the other AIs. Their names and logos belong to them. The logos are drawn by [Lobe Icons](assets/fonts/ai-logos-license.txt) (MIT License).

[Terms of service](TERMS.md) · [Privacy policy](PRIVACY.md) · [MIT License](LICENSE)
