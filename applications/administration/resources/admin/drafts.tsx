import type { FormEvent } from "react";
export function hasChanges(e: FormEvent<HTMLFormElement>) {
  return Array.from(e.currentTarget.elements).some((field) => {
    if (field instanceof HTMLInputElement)
      return field.type === "checkbox"
        ? field.checked !== field.defaultChecked
        : field.value !== field.defaultValue;
    if (field instanceof HTMLSelectElement)
      return (
        field.selectedIndex !==
        Math.max(
          0,
          Array.from(field.options).findIndex((o) => o.defaultSelected),
        )
      );
    return false;
  });
}
export function differences<T>(saved: T[], edited: T[]) {
  return (
    saved.filter((x) => !edited.includes(x)).length +
    edited.filter((x) => !saved.includes(x)).length
  );
}
export function Draft({
  changed,
  children,
}: {
  changed: boolean;
  children?: React.ReactNode;
}) {
  return changed ? (
    <span className="draft" data-unsaved="true" aria-live="polite">
      {children ?? "Unsaved changes"}
    </span>
  ) : null;
}
