import { useMemo, useState } from "react";
import {
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
} from "@tanstack/react-table";
import {
  ArrowUpDown,
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  Search,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import type {
  ExportFormat,
  QueryExecutionSummary,
  ResultPage,
} from "@/types/execution";

interface QueryResultsGridProps {
  summary: QueryExecutionSummary | null;
  page: ResultPage | null;
  error: string | null;
  onPageChange: (page: number, pageSize: number) => void;
  onExport: (format: ExportFormat) => void;
}

type RowRecord = Record<string, unknown>;

export function QueryResultsGrid({
  summary,
  page,
  error,
  onPageChange,
  onExport,
}: QueryResultsGridProps) {
  const [sorting, setSorting] = useState<SortingState>([]);
  const [globalFilter, setGlobalFilter] = useState("");
  const [copiedCell, setCopiedCell] = useState<string | null>(null);

  const data: RowRecord[] = useMemo(() => {
    if (!summary || !page) return [];
    return page.rows.map((row) => {
      const obj: RowRecord = {};
      summary.columns.forEach((col, idx) => {
        obj[col.name] = row[idx] ?? null;
      });
      return obj;
    });
  }, [summary, page]);

  const columns: ColumnDef<RowRecord>[] = useMemo(() => {
    if (!summary) return [];
    return summary.columns.map((col) => ({
      accessorKey: col.name,
      header: () => (
        <div className="flex items-center justify-between gap-1.5">
          <span className="truncate font-mono">{col.name}</span>
          <span className="text-[10px] font-normal text-text-muted">
            {col.dataType}
          </span>
        </div>
      ),
      size: 160,
      minSize: 80,
      maxSize: 500,
    }));
  }, [summary]);

  const table = useReactTable({
    data,
    columns,
    state: { sorting, globalFilter },
    onSortingChange: setSorting,
    onGlobalFilterChange: setGlobalFilter,
    columnResizeMode: "onChange",
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
  });

  if (error) {
    return (
      <div className="flex h-full items-center justify-center p-4 text-xs text-danger">
        <div className="max-w-xl rounded-lg border border-danger/30 bg-danger/10 p-4 font-mono whitespace-pre-wrap">
          {error}
        </div>
      </div>
    );
  }

  if (!summary || !page) {
    return (
      <div className="flex h-full items-center justify-center text-xs text-text-muted">
        Execute a SQL query (Ctrl+Enter) to view results here.
      </div>
    );
  }

  const totalPages = Math.max(1, Math.ceil(page.totalRows / page.pageSize));

  const copyValue = async (cellId: string, value: unknown) => {
    const text = value === null || value === undefined ? "NULL" : String(value);
    await navigator.clipboard.writeText(text);
    setCopiedCell(cellId);
    setTimeout(() => setCopiedCell(null), 1200);
  };

  return (
    <div className="flex h-full flex-col overflow-hidden bg-bg-primary">
      {/* Results Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle bg-bg-secondary/60 px-3 py-1.5 text-xs">
        <div className="flex items-center gap-3">
          <span className="font-medium text-text-primary">
            {summary.totalRows.toLocaleString()} row(s)
            {summary.truncated && " (truncated at limit)"}
          </span>
          <span className="text-text-muted">{summary.durationMs} ms</span>
          <div className="relative">
            <Search className="absolute left-2 top-1.5 h-3.5 w-3.5 text-text-muted" />
            <input
              type="text"
              placeholder="Filter page..."
              value={globalFilter}
              onChange={(e) => setGlobalFilter(e.target.value)}
              className="h-6.5 w-40 rounded border border-border-subtle bg-bg-primary pl-7 pr-2 text-xs text-text-primary focus:border-accent focus:outline-none"
            />
          </div>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onExport("csv")}
            title="Export CSV"
          >
            <Download className="h-3 w-3" />
            CSV
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onExport("json")}
            title="Export JSON"
          >
            <Download className="h-3 w-3" />
            JSON
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onExport("markdown")}
            title="Export Markdown table"
          >
            <Download className="h-3 w-3" />
            MD
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onExport("sqlInserts")}
            title="Export SQL INSERT statements"
          >
            <Download className="h-3 w-3" />
            SQL
          </Button>

          <div className="flex items-center gap-1 border-l border-border-subtle pl-2">
            <Button
              variant="ghost"
              size="sm"
              disabled={page.page === 0}
              onClick={() => onPageChange(page.page - 1, page.pageSize)}
              aria-label="Previous page"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </Button>
            <span className="text-[11px] text-text-secondary px-1">
              Page {page.page + 1} / {totalPages}
            </span>
            <Button
              variant="ghost"
              size="sm"
              disabled={page.page + 1 >= totalPages}
              onClick={() => onPageChange(page.page + 1, page.pageSize)}
              aria-label="Next page"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </Button>
          </div>
        </div>
      </div>

      {/* Data Grid */}
      <div className="flex-1 overflow-auto">
        <table
          className="border-collapse text-left text-xs"
          style={{ width: table.getCenterTotalSize() }}
        >
          <thead className="sticky top-0 z-10 bg-bg-secondary border-b border-border-subtle">
            {table.getHeaderGroups().map((headerGroup) => (
              <tr key={headerGroup.id}>
                {headerGroup.headers.map((header) => (
                  <th
                    key={header.id}
                    style={{ width: header.getSize() }}
                    className="relative border-r border-border-subtle/50 px-2.5 py-1.5 font-medium text-text-secondary select-none"
                  >
                    <div
                      onClick={header.column.getToggleSortingHandler()}
                      className="flex items-center justify-between gap-1 cursor-pointer hover:text-text-primary"
                    >
                      {flexRender(
                        header.column.columnDef.header,
                        header.getContext(),
                      )}
                      <ArrowUpDown className="h-3 w-3 shrink-0 opacity-50" />
                    </div>
                    <div
                      onMouseDown={header.getResizeHandler()}
                      onTouchStart={header.getResizeHandler()}
                      className="absolute right-0 top-0 h-full w-1 cursor-col-resize hover:bg-accent"
                    />
                  </th>
                ))}
              </tr>
            ))}
          </thead>
          <tbody className="divide-y divide-border-subtle/40">
            {table.getRowModel().rows.map((row) => (
              <tr key={row.id} className="hover:bg-bg-secondary/40">
                {row.getVisibleCells().map((cell) => {
                  const val = cell.getValue();
                  const isNull = val === null || val === undefined;
                  const display = isNull
                    ? "NULL"
                    : typeof val === "object"
                      ? JSON.stringify(val)
                      : String(val);

                  return (
                    <td
                      key={cell.id}
                      style={{ width: cell.column.getSize() }}
                      onClick={() => void copyValue(cell.id, val)}
                      title="Click to copy value"
                      className={`border-r border-border-subtle/30 px-2.5 py-1.5 font-mono truncate max-w-xs cursor-pointer ${
                        isNull ? "italic text-text-muted" : "text-text-primary"
                      }`}
                    >
                      <span className="inline-flex items-center gap-1">
                        {copiedCell === cell.id && (
                          <Check className="h-3 w-3 text-success shrink-0" />
                        )}
                        {display}
                      </span>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
