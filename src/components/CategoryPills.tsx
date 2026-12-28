import { useTranslation } from "react-i18next";
import { useClipStore } from "../store/useClipStore";
import { FilterCategory } from "../types";

const FILTERS: FilterCategory[] = [
  "all",
  "pinned",
  "text",
  "bank_card",
  "code",
  "link",
  "color",
  "json_jwt",
  "image",
  "files",
];

export function CategoryPills() {
  const { t } = useTranslation();
  const { activeFilter, setActiveFilter } = useClipStore();

  return (
    <div className="flex items-center gap-1.5 overflow-x-auto border-b border-zinc-200 dark:border-zinc-800/60 px-4 py-2 no-scrollbar">
      {FILTERS.map((filter) => {
        const active = activeFilter === filter;
        return (
          <button
            key={filter}
            onClick={() => setActiveFilter(filter)}
            className={`shrink-0 rounded-full px-3 py-1 text-xs font-medium transition-all ${
              active
                ? "bg-emerald-500/20 text-emerald-500 dark:text-emerald-400 ring-1 ring-emerald-500/40"
                : "text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70"
            }`}
          >
            {t(`categories.${filter}`)}
          </button>
        );
      })}
    </div>
  );
}
