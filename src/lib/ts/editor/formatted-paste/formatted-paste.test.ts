import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hasFormatting, tidyRuns, type Block, type PastedTable } from './blocks';
import { linkOver } from './clipboard';
import { writeBlocks } from './write-blocks';

const item = (text: string, level = 0, ordered = false): Block => ({ kind: 'item', level, ordered, runs: [{ text }] });

const table: PastedTable = {
	kind: 'table',
	hasHeader: true,
	rows: [
		[[{ text: 'Name' }], [{ text: 'Score' }]],
		[[{ text: 'A_1' }], [{ text: '12' }]],
		[[], [{ text: '7' }]]
	]
};

test('tables use the syntax of the file', () => {
	assert.equal(
		writeBlocks([table], 'typst'),
		'#table(\n  columns: 2,\n  align: (left, right,),\n  table.header([*Name*], [*Score*]),\n  [A\\_1], [12],\n  [], [7],\n)'
	);
	assert.match(writeBlocks([table], 'latex'), /\\begin\{tabular\}\{lr\}/);
	assert.match(writeBlocks([table], 'markdown'), /^\| Name \| Score \|\n\| --- \| --- \|/);
});

test('styled text keeps its spaces outside the markers', () => {
	const runs = tidyRuns([{ text: 'Some ' }, { text: 'bold ', bold: true }, { text: 'text' }]);
	assert.equal(writeBlocks([{ kind: 'paragraph', runs }], 'typst'), 'Some *bold* text');
	assert.equal(writeBlocks([{ kind: 'paragraph', runs }], 'markdown'), 'Some **bold** text');
});

test('styles inside a word use functions in Typst', () => {
	const runs = [{ text: 'H' }, { text: '2', script: 'sub' as const }, { text: '(gas)' }];
	assert.equal(writeBlocks([{ kind: 'paragraph', runs }], 'typst'), 'H#sub[2];(gas)');
	assert.equal(writeBlocks([{ kind: 'paragraph', runs: [{ text: 'un' }, { text: 'real', bold: true }] }], 'typst'), 'un#strong[real]');
});

test('lists nest', () => {
	const items = [item('One'), item('Two', 1, true), item('Three')];
	assert.equal(writeBlocks(items, 'typst'), '- One\n  + Two\n- Three');
	assert.equal(
		writeBlocks(items, 'latex'),
		'\\begin{itemize}\n  \\item One\n  \\begin{enumerate}\n    \\item Two\n  \\end{enumerate}\n  \\item Three\n\\end{itemize}'
	);
});

test('plain text and code are not formatting', () => {
	assert.equal(hasFormatting([{ kind: 'paragraph', runs: [{ text: 'Plain' }] }]), false);
	assert.equal(hasFormatting([{ kind: 'code', text: 'let x = 1' }]), false);
	assert.equal(hasFormatting([{ kind: 'heading', level: 1, runs: [{ text: 'Title' }] }]), true);
});

test('an address pasted over text becomes a link', () => {
	assert.equal(linkOver('Typst ', 'https://typst.app', 'typst'), `#link("https://typst.app")[Typst] `);
	assert.equal(linkOver('Typst', 'https://typst.app/#a', 'latex'), '\\href{https://typst.app/\\#a}{Typst}');
	assert.equal(linkOver('Typst', 'https://typst.app', 'markdown'), '[Typst](https://typst.app)');
	assert.equal(linkOver('', 'https://typst.app', 'typst'), null);
	assert.equal(linkOver('https://a.org', 'https://typst.app', 'typst'), null);
	assert.equal(linkOver('Typst', 'not a link', 'typst'), null);
});
