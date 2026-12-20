# ChronoGit documentation site

Read the published documentation in [English](https://chronogit.foundation2.dev/) or [日本語](https://chronogit.foundation2.dev/ja/).
To try ChronoGit, follow [Read your first diff](https://chronogit.foundation2.dev/guides/getting-started/) or [はじめての差分確認](https://chronogit.foundation2.dev/ja/guides/getting-started/).

## Work locally

This directory contains the Astro Starlight site for both languages. Use [pnpm](https://pnpm.io/) and a Node.js version supported by the locked Astro release. Run these commands from `docs/` to start the background server.

```sh
pnpm install --frozen-lockfile
pnpm dev
```

| Command | Purpose |
| --- | --- |
| `pnpm dev` | Start the Astro server in background mode |
| `pnpm dev:status` | Show the background server status |
| `pnpm dev:logs` | Read server logs |
| `pnpm dev:stop` | Stop the background server |
| `pnpm test` | Check sitemap entries and `robots.txt` across production builds |
| `pnpm build` | Build the static site and Pagefind indexes into `dist/` |
| `pnpm preview` | Preview an existing production build |

## Deploy to Cloudflare Workers

[Wrangler](wrangler.jsonc) serves `dist/` as static assets and uses Astro's `404.html` for missing pages. In [Workers Builds](https://developers.cloudflare.com/workers/ci-cd/builds/configuration/), set the Worker name to `chronogit-docs`, the root directory to `docs/`, the build command to `pnpm build`, and the deploy command to `npx wrangler deploy`.

To check the deployment locally without publishing, run these commands from `docs/` after installing dependencies.

```sh
pnpm build
npx wrangler deploy --dry-run
```

## Content layout

English is the root locale. Japanese pages use the same relative paths under `/ja/`.

```text
src/content/docs/
├── index.mdx
├── guides/                 # First diff, navigation and review tasks
├── reference/              # Keys, CLI, keymaps, language servers and limits
├── troubleshooting/        # Failure diagnosis and recovery
├── developer/              # Architecture, terminal smoke, and release
├── tags.mdx
└── ja/
    ├── index.mdx
    ├── guides/
    ├── reference/
    ├── troubleshooting/
    ├── developer/
    └── tags.mdx
```

When changing behavior, update both language versions in the same change. Keep their file paths and `sidebar.order` values aligned so Starlight can connect translations and present matching navigation.

## Maintain the examples

The walkthrough, History, file search and architecture pages use commit `a02a8279fa` from this repository. Verify the example from the repository root without changing branches.

```sh
git show --stat a02a8279fa
git show a02a8279fa -- Cargo.toml
chronogit --view history
```

Select the commit by ID, since its position changes as new commits arrive. Check the screen labels and default keys against the running application. Keep terminal sketches short enough to preserve alignment on mobile. Working-tree search examples depend on the current files and can change independently of that commit.

Keep task instructions in the guides, default shortcuts in `reference/keys.md`, and action names in `reference/keymap.md`. Use consistent tags within each locale. The tag explorers search their own language only.

Use `.md` for ordinary pages and `.mdx` when a component improves the explanation. Include `accTitle` and `accDescr` in Mermaid diagrams for assistive technology.

````md
```mermaid
flowchart LR
    accTitle: ChronoGit request flow
    accDescr: A key press updates state and may issue a bounded read request.
    Key --> State --> Read --> Result
```
````

Inline math uses single dollar signs and display math uses double dollar signs. Both Markdown and MDX pages render it with KaTeX during the build. Escape a literal dollar sign as `\$` when it could be parsed as math.

## Site configuration

The site adapts [Ridgeline](https://github.com/karanabe/astro-theme-ridgeline/tree/3facc20e486d1abdb6015be38a88ccd9a13087d6) for ChronoGit and includes its [sitemap update](https://github.com/karanabe/astro-theme-ridgeline/commit/60324aa2c02b3af3678032de045c455f1ae221e3). Leave `hero.image` unset in both landing pages to share `src/assets/timelines.webp` with the documentation sidebar.

The header and favicon use `public/chronogit.svg`. The repository README uses `public/chronogit-wordmark.svg`, which pairs the same mark with the project name on a white background. When updating the mark, keep both SVGs in sync.

To restore the station artwork and previous logo, set `DOCS_ARTWORK=station` when starting the server or building the site. For example, run `DOCS_ARTWORK=station pnpm build`. Unset the variable to return to the default artwork.

`astro.config.mjs` owns the ChronoGit title, locales, sidebar groups, H2–H4 table of contents, Markdown processing, code theme, and public URL. `src/content.config.ts` extends Starlight frontmatter with dates and locale-scoped tags.

The `site` setting in `astro.config.mjs` fixes the public URL at `https://chronogit.foundation2.dev`. Running `pnpm build` generates canonical URLs, the sitemap, and a `robots.txt` pointing to `/sitemap-index.xml` on that domain. No environment variables are required. Set `PUBLIC_REPOSITORY_URL` only if you want to enable the GitHub and edit-page links.

The sitemap links English and Japanese translations. Set `updatedAt` in each translation's frontmatter to the date of its last significant change. The sitemap writes `<lastmod>` as a UTC date (`YYYY-MM-DD`) and omits it when `updatedAt` is missing or blank, even if `publishedAt` is set.

Theme tokens live in `src/styles/theme.css`; typography, content surfaces, responsive layout, and landing-page rules live in `src/styles/site.css`. The custom components provide page metadata, shared desktop/mobile navigation, Mermaid theme synchronization, and the locale-scoped tag explorer. On mobile, Docs and Tags move into the navigation menu; pages without a sidebar use the same compact menu for those links plus the theme and language controls.

## Validate

Run the sitemap tests and production build from `docs/` after changes.

```sh
pnpm test
pnpm build
```

Confirm that every English route has its Japanese counterpart, internal links resolve, Pagefind indexes both locales, Mermaid diagrams have accessible labels, and no starter names or placeholder URLs remain. Styling changes also need desktop/mobile and light/dark inspection with keyboard focus.

The project is licensed under either [Apache-2.0](../LICENSE-APACHE) or [MIT](../LICENSE-MIT).
