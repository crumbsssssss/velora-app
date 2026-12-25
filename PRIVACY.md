# Privacy policy

Last changed: 24 December 2026

## The short version

Velora has no server and no tracking. Signing in to Velora happens on your computer only. Its makers never see your chats, your files or anything about you.

## What stays on your computer

All of this is in the folder `.velora-canvas` in your user folder:

- your canvases, chats, folders and settings (`canvases.json`), with your display name, where the picture you picked is, and a hash of your password if you have one (never the password itself)
- your vault, unless you picked another folder for it, and your memory (`memory.md`)
- the skills you added, and pictures you allowed of your screen
- the messages between AIs, which are deleted when Velora closes

You can open, copy or delete all of it at any time. It is not encrypted, so anyone who can use your computer account can read it.

## What goes to the AI companies

When you send a message, the program of the AI you picked sends it to its company, for example to Anthropic for Claude and to OpenAI for Codex. The same goes for:

- the files, pictures and command results the AI reads while it works
- your memory, and the names of your skills, at the start of a chat (you can turn both off)
- notes from your vault that an AI opens (you can turn this off)
- one picture of your screen, only after you said yes to that one picture
- messages from another AI on your canvas, when the two are connected

What the companies do with it stands in their own privacy policies, and depends on the settings of your accounts with them.

## What else goes online

- The page for skills and plugins reads public lists from GitHub, and only when you open it or search there. GitHub then sees your internet address and what you searched for.
- The part for extensions reads the public list of MCP (registry.modelcontextprotocol.io), also only when you open it or search there. That website then sees your internet address and what you searched for.
- Velora looks on GitHub for a newer version of itself, a few times a day. GitHub then sees your internet address. You can turn this off in the settings.
- Your usage is read by asking Claude Code and Codex on your computer. They ask their own companies.
- A connection you turn on can send data to whoever made it. See their policy.

## Keys and passwords

Velora never asks for, reads or keeps the passwords and keys of your AI accounts. Your sign-ins stay with the AI programs. When you sign in to Velora with Claude, it takes only the display name and the plan from Claude Code. To let you go on with an older chat, it reads the chats that Claude Code and Codex keep on your computer, and the names of the folders you put them in in Claude's app. They are shown to you and stay where they are.

Claude can't read files that usually hold keys, such as `.env`. You can change this list in the settings. Velora can't enforce this list for the other AIs, so don't let them work in a folder with secrets in it.

## Deleting everything

Uninstall Velora and pick "Also delete my chats and notes", or delete the folder `.velora-canvas`. What the AI programs keep themselves, such as Claude Code's own history, is deleted in those programs.
