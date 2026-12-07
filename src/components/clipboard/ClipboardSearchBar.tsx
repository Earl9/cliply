import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import { Search, X } from "lucide-react";

/** 防抖窗口：用户停止输入后才把查询上报给 store。 */
const QUERY_DEBOUNCE_MS = 150;

export type ClipboardSearchBarHandle = {
  focus: () => void;
  select: () => void;
  clear: () => void;
  hasText: () => boolean;
};

type ClipboardSearchBarProps = {
  /** 当前「已应用」的查询，仅在外部程序化改动时用于回填输入框。 */
  query: string;
  onQueryChange: (query: string) => void;
};

export const ClipboardSearchBar = forwardRef<ClipboardSearchBarHandle, ClipboardSearchBarProps>(
  function ClipboardSearchBar({ query, onQueryChange }, ref) {
    const inputRef = useRef<HTMLInputElement>(null);
    // E1：输入文本由搜索栏自己持有，按键只重渲染本组件，不再牵动整棵应用树。
    const [text, setText] = useState(query);
    const lastEmittedRef = useRef(query);
    const timeoutRef = useRef<number | null>(null);

    // 外部程序化改动查询（例如点击来源标签）时回填输入框。
    useEffect(() => {
      if (query === lastEmittedRef.current) {
        return;
      }

      // External filters supersede any keystrokes still waiting to be applied.
      if (timeoutRef.current !== null) {
        window.clearTimeout(timeoutRef.current);
        timeoutRef.current = null;
      }
      lastEmittedRef.current = query;
      setText(query);
    }, [query]);

    useEffect(
      () => () => {
        if (timeoutRef.current !== null) {
          window.clearTimeout(timeoutRef.current);
        }
      },
      [],
    );

    /** 立即应用（清空按钮 / 外部指令），不做防抖。 */
    const applyQuery = useCallback(
      (nextText: string) => {
        if (timeoutRef.current !== null) {
          window.clearTimeout(timeoutRef.current);
          timeoutRef.current = null;
        }

        lastEmittedRef.current = nextText;
        setText(nextText);
        onQueryChange(nextText);
      },
      [onQueryChange],
    );

    /** 输入框按键：本地立即回显，防抖后才上报。 */
    const emitQuery = useCallback(
      (nextText: string) => {
        setText(nextText);

        if (timeoutRef.current !== null) {
          window.clearTimeout(timeoutRef.current);
        }

        timeoutRef.current = window.setTimeout(() => {
          timeoutRef.current = null;
          lastEmittedRef.current = nextText;
          onQueryChange(nextText);
        }, QUERY_DEBOUNCE_MS);
      },
      [onQueryChange],
    );

    useImperativeHandle(
      ref,
      () => ({
        focus: () => inputRef.current?.focus(),
        select: () => inputRef.current?.select(),
        clear: () => applyQuery(""),
        hasText: () => (inputRef.current?.value ?? "").length > 0,
      }),
      [applyQuery],
    );

    return (
      <div className="cliply-search-shell flex h-[34px] min-w-0 flex-1 items-center gap-2 border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 focus-within:border-[color:var(--cliply-focus-border)]">
        <Search
          className="cliply-search-icon size-3.5 shrink-0 text-[color:var(--cliply-muted)] transition-colors"
          strokeWidth={1.85}
        />
        <input
          ref={inputRef}
          value={text}
          onChange={(event) => emitQuery(event.target.value)}
          className="min-w-0 flex-1 border-0 bg-transparent text-[13px] text-[color:var(--cliply-text)] outline-none placeholder:text-[color:var(--cliply-placeholder)]"
          placeholder="搜索内容、来源或标签"
          aria-label="搜索剪贴板"
        />
        {text ? (
          <button
            type="button"
            aria-label="清空搜索"
            title="清空搜索"
            onClick={() => {
              applyQuery("");
              inputRef.current?.focus();
            }}
            className="cliply-interactive grid size-5 place-items-center rounded-[4px] text-[color:var(--cliply-muted)] hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]"
          >
            <X className="size-3.5" />
          </button>
        ) : (
          <span className="cliply-command-key shrink-0" aria-hidden="true">
            Ctrl K
          </span>
        )}
      </div>
    );
  },
);
