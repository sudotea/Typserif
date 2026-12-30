<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="static/logo-mark-light.svg" />
    <img src="static/logo-mark-dark.svg" width="96" alt="Typserif logo" />
  </picture>
</p>

# Typserif

[![Version](https://img.shields.io/badge/version-2.5.5-blue.svg)](https://github.com/sudotea/Typserif/releases)
[![Typst](https://img.shields.io/badge/Typst-0.15.1-239dad?logo=typst&logoColor=white)](https://typst.app/)
[![Rust](https://img.shields.io/badge/Rust-1.92+-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![SvelteKit](https://img.shields.io/badge/SvelteKit-5-ff3e00?logo=svelte&logoColor=white)](https://svelte.dev/docs/kit)
[![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?logo=tailwindcss&logoColor=white)](https://tailwindcss.com/)
[![Bun](https://img.shields.io/badge/Bun-latest-black?logo=bun&logoColor=white)](https://bun.sh/)
[![Docker](https://img.shields.io/badge/Docker-ready-2496ED?logo=docker&logoColor=white)](https://sudotea.github.io/Typserif/self-hosting/install/)
[![Documentation](https://img.shields.io/badge/docs-online-526CFE?logo=materialformkdocs&logoColor=white)](https://sudotea.github.io/Typserif/)
[![License](https://img.shields.io/badge/license-Apache_2.0-green.svg)](LICENSE)
[![Discord](https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white)](https://discord.gg/gRsKdTYj7A)

Typserif is a self-hosted place to write, organize and share [Typst](https://typst.app/) documents in your browser. Write on one side, see the finished pages on the other, and work on the same document with other people at the same time.

> [!NOTE]
> Typserif is a community project. It is not affiliated with, endorsed by, or supported by the official Typst project. It uses the open-source Typst compiler, and links to Typst documentation and Typst Universe open the official Typst website. Please report problems on the [Typserif issue tracker](https://github.com/sudotea/Typserif/issues).

Questions and ideas are welcome on the [Typserif Discord](https://discord.gg/gRsKdTYj7A).

Full documentation, including a user guide, self-hosting, administration and the API reference, is at **[sudotea.github.io/Typserif](https://sudotea.github.io/Typserif/)**.

## Features

- **Live Preview**: Pages update as you type. Click the preview to jump to its source, or write directly on the pages.
- **Typst and LaTeX**: A full editor with autocompletion, inline errors, a formatting toolbar and `/` commands. LaTeX is off until an administrator turns it on.
- **Real-Time Collaboration**: Edit together with live cursors, comments, mentions, suggestions and version history.
- **Drive and Projects**: Folders, tags, search inside documents, and multi-file projects for books and theses.
- **Teams and Sharing**: Shared team spaces with roles, share links with passwords and expiry dates, and public links to the latest PDF.
- **Templates and Packages**: Start from any Typst Universe template, or publish your own templates and packages on your server.
- **Citations**: Personal and team reference libraries, entries from a DOI or arXiv ID, and Zotero sync.
- **Drawings**: Sketch diagrams together with Excalidraw and insert them into documents.
- **Git Sync and Backups**: Sync projects with GitHub, GitLab, Gitea, Forgejo or Codeberg, and back up your drive to Nextcloud, WebDAV or S3.
- **Import and Export**: Bring in Word, Markdown, LaTeX, HTML, Notion and Overleaf files, and export to PDF, HTML, PNG, SVG, Word and more.
- **Presentation Mode**: Full-screen slides with drawing tools and a speaker view with notes.
- **Developer API**: Compile Typst and LaTeX from your own code with scoped keys.
- **Desktop App**: Keep documents on your computer and in sync with [Typserif Desktop](https://github.com/sudotea/typserif-desktop).
- **Self-Hosting and Administration**: Single sign-on, themes, branding, quotas and an audit log, with SQLite, PostgreSQL or MySQL/MariaDB.

See the [user guide](https://sudotea.github.io/Typserif/guide/) and [administration guide](https://sudotea.github.io/Typserif/admin/) for everything else.

## Self-Hosting

Typserif runs as a single Docker container.

1. Generate a secret that keeps people signed in across restarts:

    ```bash
    openssl rand -hex 64
    ```

2. Save this as `docker-compose.yml` and paste the secret into `COOKIE_SECRET`:

    ```yaml
    services:
      typserif:
        image: ghcr.io/sudotea/typserif:latest
        container_name: typserif
        restart: unless-stopped
        ports:
          - "3000:3000"
        environment:
          - COOKIE_SECRET=paste-your-secret-here
          - PUBLIC_URL=http://localhost:3000
          - RUST_LOG=info
        volumes:
          - ./data:/data
    ```

3. Start it:

    ```bash
    docker compose up -d
    ```

4. Open `http://localhost:3000` and create the administrator account on the setup page.

Keep passwords and keys, such as email or sign-in provider secrets, in a `.env` file next to the compose file: copy [`example.env`](example.env) to `.env`, fill in what you need, and add `env_file: .env` to the service. `.env` is ignored by git.

Everything is stored in `./data`, so that is the folder to back up. To update, run `docker compose pull` and `docker compose up -d`; the database is upgraded automatically.

Before opening Typserif to the internet, put it behind a reverse proxy with HTTPS and set `PUBLIC_URL` to your domain. The documentation covers each step:

- [Install with Docker](https://sudotea.github.io/Typserif/self-hosting/install/)
- [HTTPS and reverse proxies](https://sudotea.github.io/Typserif/self-hosting/reverse-proxy/)
- [Updates and backups](https://sudotea.github.io/Typserif/self-hosting/updates-and-backups/)
- [Databases](https://sudotea.github.io/Typserif/self-hosting/databases/)
- [Sign-in and single sign-on](https://sudotea.github.io/Typserif/self-hosting/sign-in/) and [email](https://sudotea.github.io/Typserif/self-hosting/email/)
- [Settings reference](https://sudotea.github.io/Typserif/self-hosting/configuration/)

## Documentation

- [Your first document](https://sudotea.github.io/Typserif/start/first-document/)
- [Learn Typst and LaTeX](https://sudotea.github.io/Typserif/learn/)
- [User guide](https://sudotea.github.io/Typserif/guide/)
- [Self-hosting](https://sudotea.github.io/Typserif/self-hosting/)
- [Administration](https://sudotea.github.io/Typserif/admin/)
- [API reference](https://sudotea.github.io/Typserif/api/)
- [Contributing](https://sudotea.github.io/Typserif/development/)

## Contributors

Thanks to everyone who has contributed to Typserif:

| [<img src="https://github.com/SirBlobby.png?size=128" width="64" alt="SirBlobby"><br>SirBlobby](https://github.com/SirBlobby) | [<img src="https://github.com/nikhilweee.png?size=128" width="64" alt="Nikhil Verma"><br>Nikhil Verma](https://github.com/nikhilweee) | [<img src="https://github.com/douxev.png?size=128" width="64" alt="douxev"><br>douxev](https://github.com/douxev) | [<img src="https://github.com/oskardotglobal.png?size=128" width="64" alt="oskardotglobal"><br>oskardotglobal](https://github.com/oskardotglobal) | [<img src="https://github.com/h4ckua11.png?size=128" width="64" alt="h4ckua11"><br>h4ckua11](https://github.com/h4ckua11) | [<img src="https://github.com/mission-deny-the-mission.png?size=128" width="64" alt="mission-deny-the-mission"><br>mission-deny-the-mission](https://github.com/mission-deny-the-mission) | [<img src="https://github.com/Simsva.png?size=128" width="64" alt="Simsva"><br>Simsva](https://github.com/Simsva) | [<img src="https://github.com/RaoniSilvestre.png?size=128" width="64" alt="Raoni Silva"><br>Raoni Silva](https://github.com/RaoniSilvestre) |
|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|

See the [Contributing guide](https://sudotea.github.io/Typserif/development/) to get involved.

## Acknowledgements

Typserif is built on the work of many open-source projects and services:

- [Typst](https://typst.app/) and its open-source [compiler](https://github.com/typst/typst), which turns documents into PDF, PNG, SVG and HTML (Apache License 2.0). Thanks to the Typst team and contributors for making it possible to build tools like this.
- The authors of the packages and templates on [Typst Universe](https://typst.app/universe), which Typserif downloads and offers as templates.
- [tinymist](https://github.com/Myriad-Dreamin/tinymist) for language server features such as completions and hover help.
- [Tectonic](https://tectonic-typesetting.github.io/) for compiling LaTeX documents.
- [Hayagriva](https://github.com/typst/hayagriva), Typst's bibliography format, used for `.yml` reference files.
- [Pandoc](https://pandoc.org/) for converting to and from Word, Markdown, LaTeX and HTML.
- [SvelteKit](https://svelte.dev/docs/kit), [Svelte](https://svelte.dev/), [Vite](https://vite.dev/) and [Tailwind CSS](https://tailwindcss.com/) for the web app.
- [CodeMirror](https://codemirror.net/) for the editor, with [codemirror-lang-typst](https://www.npmjs.com/package/codemirror-lang-typst) and [codemirror-lang-latex](https://www.npmjs.com/package/codemirror-lang-latex) for highlighting.
- [Yjs](https://yjs.dev/), [y-websocket](https://github.com/yjs/y-websocket) and [y-codemirror.next](https://github.com/yjs/y-codemirror.next) in the browser, and [yrs](https://github.com/y-crdt/y-crdt) on the server, for live collaboration.
- [PDF.js](https://mozilla.github.io/pdf.js/) for PDF previews, [Chart.js](https://www.chartjs.org/) for charts and [Iconify](https://iconify.design/) for icons.
- [Rust](https://www.rust-lang.org/), [Tokio](https://tokio.rs/), [Axum](https://github.com/tokio-rs/axum) and [SQLx](https://github.com/launchbadge/sqlx) for the server, with [lettre](https://github.com/lettre/lettre) for email, [redis-rs](https://github.com/redis-rs/redis-rs) for running several copies and [object_store](https://github.com/apache/arrow-rs-object-store) for S3 storage.
- [Catppuccin](https://catppuccin.com/) and the other color palettes that inspired the built-in themes.
- The services behind the citation tools: [doi.org](https://www.doi.org/), [Crossref](https://www.crossref.org/), [DataCite](https://datacite.org/), [arXiv](https://arxiv.org/), the [National Library of Medicine](https://www.ncbi.nlm.nih.gov/) for PubMed and PMC, [Semantic Scholar](https://www.semanticscholar.org/), [ORCID](https://orcid.org/) and [Zotero](https://www.zotero.org/).
- [Git](https://git-scm.com/), and the GitHub and GitLab APIs used by Git sync.

Each project keeps its own license. Typserif is not affiliated with any of them.

## License

Typserif is released under the [Apache License 2.0](LICENSE).

Typserif uses the [Typst](https://github.com/typst/typst) compiler, which is also released under the Apache License 2.0.

## Disclaimer

Typserif is a community application and is not affiliated with, endorsed by, or supported by the official Typst project. "Typst" is used only to describe the document language Typserif works with. Links to Typst documentation and Typst Universe open the official Typst website.

## Previews

<table>
  <tr>
    <td width="50%"><img src="preview/drive.png" alt="Drive view" width="100%"></td>
    <td width="50%"><img src="preview/editor.png" alt="Editor view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/latex.png" alt="LaTeX editor view" width="100%"></td>
    <td width="50%"><img src="preview/templates.png" alt="Templates view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/packages.png" alt="Packages view" width="100%"></td>
    <td width="50%"><img src="preview/teams.png" alt="Team spaces view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/git.png" alt="Git settings view" width="100%"></td>
    <td width="50%"><img src="preview/citations.png" alt="Citation settings view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/settings.png" alt="Settings view" width="100%"></td>
    <td width="50%"><img src="preview/site-settings.png" alt="Site settings view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/comments.png" alt="Comments view" width="100%"></td>
    <td width="50%"><img src="preview/suggestion.png" alt="Suggestions view" width="100%"></td>
  </tr>
  <tr>
    <td width="50%"><img src="preview/themes.png" alt="Theme editor view" width="100%"></td>
    <td width="50%"><img src="preview/login.png" alt="Sign-in view" width="100%"></td>
  </tr>
</table>

## Donate

If you like this project, consider donating to me. It will help me to maintain this project and make more projects like this.

As a broke college student, every donation goes straight to the important things: textbooks, energy drinks, and upgrading my diet from instant ramen to slightly more expensive instant ramen.

<div align="center">

<a href="https://ko-fi.com/sirblob"><img src="https://img.shields.io/badge/Donate_on_Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" height="40" alt="Donate on Ko-fi" /></a>

</div>
