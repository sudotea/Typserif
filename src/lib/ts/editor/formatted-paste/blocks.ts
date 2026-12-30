export type PasteSyntax = 'typst' | 'latex' | 'markdown';

export interface TextStyle {
	bold?: boolean;
	italic?: boolean;
	underline?: boolean;
	strike?: boolean;
	code?: boolean;
	script?: 'sub' | 'super';
	link?: string;
}

export interface TextRun extends TextStyle {
	text: string;
}

export interface ListItem {
	kind: 'item';
	level: number;
	ordered: boolean;
	runs: TextRun[];
}

export interface PastedTable {
	kind: 'table';
	rows: TextRun[][][];
	hasHeader: boolean;
}

export type Block =
	| { kind: 'heading'; level: number; runs: TextRun[] }
	| { kind: 'paragraph'; runs: TextRun[] }
	| { kind: 'quote'; runs: TextRun[] }
	| { kind: 'code'; text: string }
	| { kind: 'rule' }
	| ListItem
	| PastedTable;

const STYLE_KEYS = ['bold', 'italic', 'underline', 'strike', 'code', 'script', 'link'] as const;

function isSameStyle(first: TextRun, second: TextRun) {
	return STYLE_KEYS.every((key) => (first[key] || undefined) === (second[key] || undefined));
}

function isStyled(run: TextRun) {
	return STYLE_KEYS.some((key) => Boolean(run[key]));
}

export function plainText(runs: TextRun[]) {
	return runs.map((run) => run.text).join('');
}

function splitOuterSpaces(run: TextRun): TextRun[] {
	const [, before, text, after] = /^(\s*)([\s\S]*?)(\s*)$/.exec(run.text)!;
	return [{ text: before }, { ...run, text }, { text: after }].filter((part) => part.text !== '');
}

export function tidyRuns(runs: TextRun[]): TextRun[] {
	const tidied: TextRun[] = [];
	for (const run of runs.flatMap(splitOuterSpaces)) {
		const last = tidied.at(-1);
		if (last && isSameStyle(last, run)) last.text += run.text;
		else tidied.push({ ...run });
	}
	let endsWithSpace = true;
	for (const run of tidied) {
		run.text = run.text.replace(/ *\n */g, '\n').replace(/ {2,}/g, ' ');
		if (endsWithSpace) run.text = run.text.replace(/^ +/, '');
		if (run.text) endsWithSpace = /\s$/.test(run.text);
	}
	if (tidied.length > 0) {
		tidied[0].text = tidied[0].text.trimStart();
		tidied[tidied.length - 1].text = tidied[tidied.length - 1].text.trimEnd();
	}
	return tidied.filter((run) => run.text !== '');
}

export function hasFormatting(blocks: Block[]) {
	if (blocks.every((block) => block.kind === 'code')) return false;
	if (blocks.length === 1 && blocks[0].kind === 'paragraph' && blocks[0].runs.every((run) => run.code)) return false;
	return blocks.some((block) => block.kind !== 'paragraph' || block.runs.some(isStyled));
}
