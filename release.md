## Before you update

- **Back up your data first.** This version adds columns to the database when it starts. See [updates and backups](https://sudotea.github.io/Typserif/self-hosting/updates-and-backups/).
- Share links with the **Suggester** or **Editor** role now let visitors comment and suggest changes without an account. Check your links if you do not want that.
- Behind a reverse proxy, set [`TRUST_PROXY_HEADERS`](https://sudotea.github.io/Typserif/self-hosting/reverse-proxy/), otherwise all visitors without an account share one limit for comments.
- Update the server before [Typserif Desktop 2.5.4](https://github.com/sudotea/typserif-desktop/releases), which uses the new routes.

## Additions

- Comment and suggest changes through a share link without an account, with a name or as **Anonymous** (#87, 5244467)
- Turn a folder into a project from its menu (0cd83ed)
- Paste tables, links and formatted text as code. `Ctrl+Shift+V` pastes plain text (25eeca8)
- Follow the light or dark mode of your system (e3728a7)
- The Nano sign in the character picker, by dhyabi2 in #86 (6916fa6)

## Improvements

- Typserif Desktop can turn folders into projects and save themes to your account (0cd83ed)
- Changes by people without an account are saved in the version history as **Anonymous** (5244467)

## Fixes

- Comments made through a share link without an account are saved (#87, 5244467)
- Sign-in providers and other outgoing requests accept certificates trusted by the system (#85, 4d37721)

**Full Changelog**: https://github.com/sudotea/Typserif/compare/2.5.5...2.5.6
