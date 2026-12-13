import { Check, Copy, AlertCircle } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import rehypeHighlight from "rehype-highlight";
import rehypeKatex from "rehype-katex";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";

function legacyCopy(text: string): boolean {
  const prev = document.activeElement as HTMLElement | null;
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
  document.body.append(area);
  area.select();
  try {
    return document.execCommand("copy");
  } finally {
    area.remove();
    prev?.focus({ preventScroll: true });
  }
}

function CodeBlock({ children }: { children: ReactNode }) {
  const preRef = useRef<HTMLPreElement>(null);
  const timerRef = useRef<number | null>(null);
  const [status, setStatus] = useState<"idle" | "copied" | "failed">("idle");

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  async function handleCopy() {
    const raw = preRef.current?.innerText.trim() ?? "";
    if (!raw) return;

    let ok = false;
    try {
      await navigator.clipboard.writeText(raw);
      ok = true;
    } catch {
      ok = legacyCopy(raw);
    }

    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
    }
    setStatus(ok ? "copied" : "failed");
    timerRef.current = window.setTimeout(() => setStatus("idle"), 2000);
  }

  return (
    <div className="relative my-2.5 rounded-lg border border-white/12 bg-slate-950/85">
      <div className="absolute top-1.5 right-1.5 z-10 flex items-center gap-1.5">
        <span
          role="status"
          className={`text-[11px] font-medium px-1.5 py-0.5 rounded bg-slate-900/95 border border-white/15 transition-opacity ${
            status === "idle" ? "opacity-0 pointer-events-none" : "opacity-100"
          } ${status === "failed" ? "text-rose-300" : "text-emerald-300"}`}
        >
          {status === "copied" ? "Copied" : status === "failed" ? "Copy failed" : ""}
        </span>
        <button
          type="button"
          onClick={handleCopy}
          aria-label="Copy code"
          className="inline-flex min-w-6 min-h-6 items-center justify-center rounded border border-white/15 bg-slate-900/90 px-1.5 py-1 text-slate-300 hover:bg-slate-800 hover:text-white cursor-pointer"
        >
          {status === "copied" ? (
            <Check className="h-3.5 w-3.5 text-emerald-400" aria-hidden="true" />
          ) : status === "failed" ? (
            <AlertCircle className="h-3.5 w-3.5 text-rose-400" aria-hidden="true" />
          ) : (
            <Copy className="h-3.5 w-3.5" aria-hidden="true" />
          )}
        </button>
      </div>
      <pre
        ref={preRef}
        className="overlay-scroll overflow-x-auto p-3 pr-14 text-xs leading-relaxed"
      >
        {children}
      </pre>
    </div>
  );
}

export function MarkdownView({ content }: { content: string }) {
  return (
    <div className="markdown-body">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[rehypeKatex, rehypeHighlight]}
        components={{
          pre: ({ children }) => <CodeBlock>{children}</CodeBlock>,
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
