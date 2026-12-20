import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { constants, cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

const site = 'https://chronogit.foundation2.dev';

test('sitemaps track translated pages and their update dates across builds', async (t) => {
	const root = await mkdtemp(join(tmpdir(), 'chronogit-sitemap-'));
	t.after(() => rm(root, { recursive: true, force: true }));
	// Astro resolves component styles relative to the build root, including dependencies.
	for (const path of ['src', 'public', 'astro.config.mjs', 'package.json', 'tsconfig.json', 'node_modules']) {
		await cp(new URL(`../${path}`, import.meta.url), join(root, path), {
			recursive: true,
			verbatimSymlinks: true,
			mode: constants.COPYFILE_FICLONE,
		});
	}

	const output = (file) => readFile(join(root, 'dist', file), 'utf8');
	function build() {
		execFileSync('pnpm', ['build'], {
			cwd: root,
			env: { ...process.env, ASTRO_TELEMETRY_DISABLED: '1' },
			timeout: 120_000,
		});
	}

	async function page(locale, dateField) {
		await writeFile(join(root, 'src/content/docs', locale, 'guides/fixture.md'), [
			'---',
			'title: Sitemap fixture',
			`slug: ${locale}guides/custom-slug`,
			'publishedAt: 2026-09-01',
			dateField,
			'---',
		].join('\n'));
	}
	await page('', 'updatedAt: 2026-09-23T23:30:00-03:00');
	await page('ja/', 'updatedAt: 2026-09-25');
	await writeFile(join(root, 'src/content/docs/guides/draft.md'), '---\ntitle: Draft\ndraft: true\n---\n');

	build();
	assert.ok((await output('robots.txt')).split('\n').includes(`Sitemap: ${site}/sitemap-index.xml`));
	const index = await output('sitemap-index.xml');
	assert.ok(index.includes(`<loc>${site}/sitemap-0.xml</loc>`));
	assert.match(index, /<lastmod>\d{4}-\d{2}-\d{2}<\/lastmod>/);

	async function checkEntries(dates) {
		const xml = await output('sitemap-0.xml');
		assert.doesNotMatch(xml, /\/(?:ja\/)?(?:404(?:\.html)?|guides\/draft)\/?</);
		const entries = new Map();
		for (const [, loc, content] of xml.matchAll(/<url><loc>([^<]+)<\/loc>([\s\S]*?)<\/url>/g)) {
			assert.ok(!entries.has(loc), `Duplicate sitemap URL: ${loc}`);
			entries.set(loc, content);
		}
		for (const locale of ['', 'ja/']) {
			const url = `${site}/${locale}guides/custom-slug/`;
			const entry = entries.get(url);
			assert.ok(entry, `Missing sitemap URL: ${url}`);
			assert.ok(entry.includes(`hreflang="en" href="${site}/guides/custom-slug/"`));
			assert.ok(entry.includes(`hreflang="ja" href="${site}/ja/guides/custom-slug/"`));
			assert.equal(entry.match(/<lastmod>([^<]+)<\/lastmod>/)?.[1], dates[locale]);
		}
	}
	await checkEntries({ '': '2026-09-24', 'ja/': '2026-09-25' });

	await page('', '');
	await page('ja/', 'updatedAt:');
	build();
	await checkEntries({});
});
