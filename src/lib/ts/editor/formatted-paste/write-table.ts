import { isNumberColumn } from '../../data-table/best-values';
import { plainText, type PastedTable, type PasteSyntax, type TextRun } from './blocks';
import { writeText } from './write-text';

function boldCell(cell: TextRun[]) {
	return cell.map((run) => (run.text.trim() ? { ...run, bold: true } : run));
}

function columnAlignments({ rows, hasHeader }: PastedTable) {
	const body = rows.slice(hasHeader ? 1 : 0).map((row) => row.map(plainText));
	return rows[0].map((_, column) => (isNumberColumn(body, column) ? 'right' : 'left'));
}

function writeTypstTable(table: PastedTable) {
	const cells = (row: TextRun[][]) => row.map((cell) => `[${writeText(cell, 'typst')}]`).join(', ');
	const alignments = columnAlignments(table);
	const [firstRow, ...otherRows] = table.rows;
	const body = table.hasHeader ? otherRows : table.rows;
	return [
		'#table(',
		`  columns: ${firstRow.length},`,
		...(alignments.includes('right') ? [`  align: (${alignments.join(', ')},),`] : []),
		...(table.hasHeader ? [`  table.header(${cells(firstRow.map(boldCell))}),`] : []),
		...body.map((row) => `  ${cells(row)},`),
		')'
	].join('\n');
}

function writeLatexTable(table: PastedTable) {
	const line = (row: TextRun[][]) => `  ${row.map((cell) => writeText(cell, 'latex')).join(' & ')} \\\\`;
	const [firstRow, ...otherRows] = table.rows;
	const body = table.hasHeader ? otherRows : table.rows;
	return [
		`\\begin{tabular}{${columnAlignments(table).map((alignment) => alignment[0]).join('')}}`,
		'  \\hline',
		...(table.hasHeader ? [line(firstRow.map(boldCell)), '  \\hline'] : []),
		...body.map(line),
		'  \\hline',
		'\\end{tabular}'
	].join('\n');
}

function writeMarkdownTable({ rows, hasHeader }: PastedTable) {
	const line = (cells: string[]) => `| ${cells.join(' | ')} |`;
	const written = rows.map((row) => line(row.map((cell) => writeText(cell, 'markdown').replaceAll('|', '\\|'))));
	const divider = line(rows[0].map(() => '---'));
	const header = hasHeader ? written[0] : line(rows[0].map(() => ' '));
	return [header, divider, ...written.slice(hasHeader ? 1 : 0)].join('\n');
}

export function writeTable(table: PastedTable, syntax: PasteSyntax): string {
	if (syntax === 'typst') return writeTypstTable(table);
	return syntax === 'latex' ? writeLatexTable(table) : writeMarkdownTable(table);
}
