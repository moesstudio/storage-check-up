import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F02: Inspect thermal trend & set overheating alert", () => {
  test("F02-H1 & F02-N1: Temperature chart ranges, data table, and alert threshold validation", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S02&driveIndex=1");

    await expect(page.getByText(/Temperature Trend/i)).toBeVisible();
    await page.getByRole("button", { name: "7d" }).click();
    await expect(page.getByText("Temperature Trend (7d)")).toBeVisible();
    await page.getByRole("button", { name: /Data Table/i }).click();
    await expect(page.getByRole("columnheader", { name: "Drive Temp" })).toBeVisible();
    await expectAccessible(page);

    // Navigate to S09 Alerts
    await page.goto("/?screen=S09");
    await expectAccessible(page);

    // Negative: warn >= critical validation
    await page.getByLabel(/Warning Threshold/i).fill("65");
    await page.getByLabel(/Critical Threshold/i).fill("55");
    await page.getByRole("button", { name: /Save Rule/i }).click();
    await expect(
      page.getByText(/Warning threshold must be strictly lower than critical threshold/i)
    ).toBeVisible();

    // Valid threshold save
    await page.getByLabel(/Warning Threshold/i).fill("49");
    await page.getByLabel(/Critical Threshold/i).fill("59");
    await page.getByRole("button", { name: /Save Rule/i }).click();
    await expect(page.getByText(/Alert threshold and delivery channels saved/i)).toBeVisible();

    diag.assertClean();
  });

  test("F02-E1: Sensor unsupported empty state on USB drive", async ({ page }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S02&driveIndex=2");
    await expect(page.getByText(/Temperature sensor not reported/i)).toBeVisible();
    diag.assertClean();
  });
});
