import "./style.css";
import { createInertiaApp } from "@inertiajs/react";

void createInertiaApp({
  resolve: async (name) => {
    if (name !== "Administration") throw Error("Unknown page");
    return (await import("./administration")).default;
  },
  progress: { color: "#12624e" },
});
