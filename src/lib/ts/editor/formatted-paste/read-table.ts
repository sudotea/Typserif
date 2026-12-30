import { plainText, type PastedTable, type TextRun } from './blocks';

const MAX_SPAN = 50;

type Grid = TextRun[][][];

function cellSpan(value: number) {
	return Math.min(Math.max(value || 1, 1), MAX_SPAN);
}

function fillGrid(rows: HTMLTableRowElement[], readCell: (cell: Element) => TextRun[]): Grid {
	const grid: Grid = rows.map(() => []);
	rows.forEach((row, rowIndex) => {
		let column = 0;
		for (const cell of row.cells) {
			while (grid[rowIndex][column]) column++;
			const lastRow = Math.min(rowIndex + cellSpan(cell.rowSpan), rows.length);
			const lastColumn = column + cellSpan(cell.colSpan);
			for (let filledRow = rowIndex; filledRow < lastRow; filledRow++) {
				for (let filledColumn = column; filledColumn < lastColumn; filledColumn++) grid[filledRow][filledColumn] = [];
			}
			grid[rowIndex][column] = readCell(cell);
			column = lastColumn;
		}
	});
	const columnCount = Math.max(0, ...grid.map((row) => row.length));
	return grid.map((row) => Array.from({ length: columnCount }, (_, column) => row[column] ?? []));
}

const isFilled = (cell: TextRun[]) => plainText(cell).trim() !== '';

function withoutEmptyEdges(grid: Grid): Grid {
	const lastRow = grid.findLastIndex((row) => row.some(isFilled));
	const lastColumn = Math.max(-1, ...grid.map((row) => row.findLastIndex(isFilled)));
	return grid.slice(0, lastRow + 1).map((row) => row.slice(0, lastColumn + 1));
}

function isBoldRow(row: TextRun[][]) {
	const filled = row.filter(isFilled);
	return filled.length > 0 && filled.every((cell) => cell.every((run) => run.bold || run.text.trim() === ''));
}

function startsWithHeader(firstRow: HTMLTableRowElement, grid: Grid) {
	if (grid.length < 2) return false;
	const cells = [...firstRow.cells];
	const isMarked = cells.length > 0 && cells.every((cell) => cell.localName === 'th');
	return isMarked || (isBoldRow(grid[0]) && !grid.slice(1).every(isBoldRow));
}

export function readTable(element: HTMLTableElement, readCell: (cell: Element) => TextRun[]): PastedTable | null {
	const rows = [...element.rows];
	const grid = withoutEmptyEdges(fillGrid(rows, readCell));
	const holdsOneCell = grid.length === 1 && grid[0].length === 1;
	if (grid.length === 0 || holdsOneCell) return null;
	return { kind: 'table', rows: grid, hasHeader: startsWithHeader(rows[0], grid) };
}
