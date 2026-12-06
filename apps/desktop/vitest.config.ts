import { defineConfig } from "vitest/config";

const allTests = "src/**/*.test.{ts,tsx}";
// Only reviewed pure parsing, formatting, and catalog tests opt into Node.
// The complement stays in jsdom, including all new tests by default.
const nodeTests = [
  "src/api/schemas/modelHealthRecovery.test.ts",
  "src/features/console/cashAmount.test.ts",
  "src/features/console/chataibotProbeModels.test.ts",
  "src/features/console/declarativeProviderSpec.test.ts",
  "src/features/console/displayLabel.test.ts",
  "src/features/console/lumalabsProbeModels.test.ts",
  "src/features/console/modelCompanyFamilies.test.ts",
  "src/features/console/requestWait.test.ts",
  "src/features/console/udioProbeModels.test.ts",
];
const excluded = ["e2e/**/*.spec.ts", "node_modules/**", "dist/**"];

export default defineConfig({
  test: {
    maxWorkers: 4,
    projects: [
      {
        test: {
          name: "unit-node",
          environment: "node",
          include: nodeTests,
          exclude: excluded,
          globals: true,
          isolate: true,
          restoreMocks: true,
        },
      },
      {
        test: {
          name: "ui-dom",
          environment: "jsdom",
          environmentOptions: { jsdom: { url: "https://gateway.test/ui/" } },
          include: [allTests],
          exclude: [...excluded, ...nodeTests],
          globals: true,
          isolate: true,
          restoreMocks: true,
          testTimeout: 15_000,
          setupFiles: ["./src/test/setup.ts"],
        },
      },
    ],
  },
});
