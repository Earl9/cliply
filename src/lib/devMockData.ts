import type { ClipboardItem } from "@/lib/clipboardTypes";

/**
 * D6：开发用假数据的唯一入口。
 *
 * `@/lib/mockClipboardItems`（254 行样本记录）原先被 store 与 repository 静态
 * import，于是不管什么构建模式都会被打进 `dist/`。这里改成一条只在
 * `import.meta.env.DEV` 下成立、且使用动态 `import()` 的加载器：生产构建会把
 * 整个分支摇掉，样本数据不再出现在产物里。
 */
let cache: ClipboardItem[] | null = null;

export async function loadDevelopmentMockItems(): Promise<ClipboardItem[]> {
  if (!import.meta.env.DEV) {
    return [];
  }

  if (cache) {
    return cache;
  }

  const module = await import("@/lib/mockClipboardItems");
  cache = module.mockClipboardItems;
  return cache;
}