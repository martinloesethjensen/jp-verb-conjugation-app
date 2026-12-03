import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import SiteHeader from './SiteHeader.svelte';
import type { Me } from './api.ts';

const admin: Me = { email: 'm@x', display_name: 'Martin', role: 'admin', public_role: 'owner', public_name: null };
const reviewer: Me = { ...admin, display_name: 'Aiko', role: 'reviewer', public_role: 'teacher' };

test('the mark has furigana and the name', () => {
	const { body } = render(SiteHeader, { props: { me: null } });
	expect(body).toContain('<ruby>添削<rt>てんさく</rt></ruby>');
	expect(body).toContain('Kotoba Table');
	expect(body).not.toContain('Sign out');
});

test('admins see Reviewers; everyone sees their initial, name and Sign out', () => {
	const a = render(SiteHeader, { props: { me: admin } }).body;
	expect(a).toContain('href="/admin"');
	expect(a).toContain('>M<');
	expect(a).toContain('href="/cdn-cgi/access/logout"');
	const r = render(SiteHeader, { props: { me: reviewer } }).body;
	expect(r).not.toContain('href="/admin"');
	expect(r).toContain('Aiko');
});

test('the phone account menu holds the same links', () => {
	const { body } = render(SiteHeader, { props: { me: admin } });
	expect(body).toMatch(/<details class="account-menu[^"]*"[\s\S]*href="\/settings"[\s\S]*Sign out[\s\S]*<\/details>/);
});

test('the phone account menu closes after navigating, on Escape and on an outside tap', () => {
	const source = readFileSync(new URL('./SiteHeader.svelte', import.meta.url), 'utf8');
	expect(source).toMatch(/afterNavigate\(\s*\(\)\s*=>\s*\(?menuOpen = false/);
	expect(source).toMatch(/key === 'Escape'/);
	expect(source).toMatch(/bind:open=\{menuOpen\}/);
});

test('the brand link is a 44px target', () => {
	const source = readFileSync(new URL('./SiteHeader.svelte', import.meta.url), 'utf8');
	expect(source).toMatch(/\.name \{[^}]*min-height: 44px/);
});

test('teachers and the owner get an Inbox link; reviewers do not', () => {
	const teacher: Me = { ...reviewer, display_name: 'Keiko', role: 'teacher' };
	for (const me of [admin, teacher]) {
		const { body } = render(SiteHeader, { props: { me } });
		expect(body.match(/href="\/inbox"/g)?.length, me.role).toBe(2);
	}
	expect(render(SiteHeader, { props: { me: reviewer } }).body).not.toContain('href="/inbox"');
});

test('signed-in people get the replies bell', () => {
	expect(render(SiteHeader, { props: { me: reviewer } }).body).toContain('class="bell');
	expect(render(SiteHeader, { props: { me: null } }).body).not.toContain('class="bell');
});

test('the header links to Settings, not the old Account page', () => {
	const { body } = render(SiteHeader, { props: { me: reviewer } });
	expect(body).toContain('href="/settings"');
	expect(body).toContain('>Settings<');
	expect(body).not.toContain('href="/account"');
});

test('everyone gets Your contributions, before Settings, in the nav and the phone menu', () => {
	for (const me of [admin, reviewer]) {
		const { body } = render(SiteHeader, { props: { me } });
		expect(body.match(/href="\/contributions"/g)?.length, me.role).toBe(2);
		expect(body).toContain('Your contributions');
		expect(body.indexOf('href="/contributions"')).toBeLessThan(body.indexOf('href="/settings"'));
	}
	const menu = render(SiteHeader, { props: { me: reviewer } }).body.split('class="account-menu')[1];
	expect(menu.indexOf('/contributions')).toBeLessThan(menu.indexOf('/settings'));
});

test('everyone gets Courses between Inbox and Your contributions, in the nav and the phone menu', () => {
	for (const me of [admin, reviewer]) {
		const { body } = render(SiteHeader, { props: { me } });
		expect(body.match(/href="\/courses"/g)?.length, me.role).toBe(2);
		expect(body.indexOf('href="/courses"')).toBeLessThan(body.indexOf('href="/contributions"'));
	}
	const nav = render(SiteHeader, { props: { me: admin } }).body;
	expect(nav.indexOf('href="/inbox"')).toBeLessThan(nav.indexOf('href="/courses"'));
});

test('the phone menu keeps the desktop order: Inbox, Courses, Your contributions, Settings', () => {
	const menu = render(SiteHeader, { props: { me: admin } }).body.split('class="account-menu')[1];
	const at = (h: string) => menu.indexOf(`href="${h}"`);
	expect(at('/inbox')).toBeLessThan(at('/courses'));
	expect(at('/courses')).toBeLessThan(at('/contributions'));
	expect(at('/contributions')).toBeLessThan(at('/settings'));
});

test('Courses is marked as the current page on every courses page, and only there', () => {
	for (const path of ['/courses', '/courses/edit', '/courses/add']) {
		const body = render(SiteHeader, { props: { me: admin, path } }).body;
		expect(body, path).toMatch(/<a href="\/courses" aria-current="page"/);
	}
	const other = render(SiteHeader, { props: { me: admin, path: '/contributions' } }).body;
	expect(other).not.toContain('aria-current="page"');
});
