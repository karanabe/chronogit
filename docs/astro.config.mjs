// @ts-check
import { defineConfig } from 'astro/config';
import { unified } from '@astrojs/markdown-remark';
import starlight from '@astrojs/starlight';
import rehypeKatex from 'rehype-katex';
import remarkMath from 'remark-math';
import rehypeMermaid from './src/plugins/rehype-mermaid.mjs';
import sitemap from './src/plugins/sitemap.mjs';

const project = {
	title: 'ChronoGit',
	description: 'A terminal UI for exploring Git history, diffs, and source code.',
};
const locales = {
	root: { label: 'English', lang: 'en' },
	ja: { label: '日本語', lang: 'ja' },
};
const repository = process.env.PUBLIC_REPOSITORY_URL?.replace(/\/$/, '');
const useStationArt = process.env.DOCS_ARTWORK === 'station';
const logo = useStationArt ? '/favicon.png' : '/chronogit.svg';

// https://astro.build/config
export default defineConfig({
	site: 'https://chronogit.foundation2.dev',
	markdown: {
		processor: unified({
			remarkPlugins: [remarkMath],
			rehypePlugins: [rehypeKatex, rehypeMermaid],
		}),
	},
	integrations: [
		sitemap(locales),
		starlight({
			title: project.title,
			description: project.description,
			logo: { src: `./public${logo}`, alt: '' },
			favicon: logo,
			locales,
			...(repository
				? {
						social: [{ icon: 'github', label: 'GitHub', href: repository }],
						editLink: { baseUrl: `${repository}/edit/master/` },
					}
				: {}),
			customCss: [
				'katex/dist/katex.min.css',
				'./src/styles/theme.css',
				'./src/styles/site.css',
				useStationArt ? './src/styles/station.css' : './src/styles/timelines.css',
			],
			components: {
				Head: './src/components/MetadataHead.astro',
				Header: './src/components/SiteHeader.astro',
				SiteTitle: './src/components/SiteNavigation.astro',
				Sidebar: './src/components/SiteSidebar.astro',
				PageTitle: './src/components/PageTitle.astro',
			},
			expressiveCode: {
				// Slack Ochin is the light theme; Tokyo Night is the dark theme.
				themes: ['slack-ochin', 'tokyo-night'],
				useStarlightUiThemeColors: true,
				defaultProps: { wrap: true },
				styleOverrides: { borderRadius: '0.75rem' },
			},
			lastUpdated: false,
			tableOfContents: { minHeadingLevel: 2, maxHeadingLevel: 4 },
			sidebar: [
				{
					label: 'Use ChronoGit',
					translations: { ja: 'ChronoGitを使う' },
					items: [{ autogenerate: { directory: 'guides' } }],
				},
				{
					label: 'Reference',
					translations: { ja: 'リファレンス' },
					items: [{ autogenerate: { directory: 'reference' } }],
				},
				{
					label: 'Troubleshooting',
					translations: { ja: 'トラブルシューティング' },
					items: [{ autogenerate: { directory: 'troubleshooting' } }],
				},
				{
					label: 'Development',
					translations: { ja: '開発' },
					items: [{ autogenerate: { directory: 'developer' } }],
				},
			],
		}),
	],
});
