import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "./tests",
  testIgnore: process.env.LENDING_TEST ? [] : ["**/lending.spec.ts"],
  workers: 1,
  reporter: "list",
  outputDir: "target/browser-results",
  use: {
    baseURL: process.env.DEMO_URL,
    launchOptions: { executablePath: process.env.BROWSER },
  },
});
