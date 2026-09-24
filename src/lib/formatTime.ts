// 全应用统一使用完整的绝对时间（列表、详情页眉、详情元数据都是同一份格式：
// `2026/09/06 19:47:56`）。这里刻意不再提供相对时间（“5 小时前”）：同一份
// 记录在列表与详情里显示的必须是同一个时刻字符串，也不能因为“刚刚/几分钟前”
// 让列表随时间自行变化（那还要求整表每分钟重渲染）。
const fullFormatter = new Intl.DateTimeFormat("zh-CN", {
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour12: false,
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
});

export function formatFullCopiedTime(value: string) {
  return fullFormatter.format(new Date(value));
}

export function formatBytes(bytes: number) {
  if (bytes < 1024) {
    return `${bytes} B`;
  }

  const kb = bytes / 1024;
  if (kb < 1024) {
    return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
  }

  const mb = kb / 1024;
  return `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`;
}