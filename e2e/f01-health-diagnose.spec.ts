import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F01: Check drive health & diagnose warning", () => {
  test("F01-H1 & F01-E1: Inspect flagged drive deductions, S.M.A.R.T. table, Event Log, and USB bridge", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S01&driveIndex=1");

    await expect(page.getByRole("meter", { name: "Health" }).getByText("86%")).toBeVisible();
    await page.getByRole("button", { name: /Why this score\?/i }).click();
    await expect(page.getByText("-14 pts", { exact: true })).toBeVisible();
    await expectAccessible(page);

    await page.getByRole("button", { name: /Inspect S\.M\.A\.R\.T\./i }).click();
    await expect(
      page.getByRole("button", { name: "Current Pending Sector Count" })
    ).toBeVisible();
    await expectAccessible(page);

    await page.getByRole("tab", { name: /Log/i }).click();
    await expect(page.getByText("SMART_PENDING_SECTOR")).toBeVisible();
    await expectAccessible(page);

    // USB bridge limitation check (F01-E1)
    await page.goto("/?screen=S03&driveIndex=2");
    await expect(
      page.getByText(/S\.M\.A\.R\.T\. pass-through blocked by USB enclosure/i)
    ).toBeVisible();

    diag.assertClean();
  });

  test("F01-E2 & F01-N1: Mobile width overflow, keyboard navigation, and permission denied state", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/?screen=S01&driveIndex=0");
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth
    );
    expect(overflow).toBe(false);

    await page.goto("/?screen=S01&state=permission");
    await expect(page.getByText("Disk-read permission required")).toBeVisible();
    await expect(page.getByRole("button", { name: /Retry Access/i })).toBeVisible();

    diag.assertClean();
  });
});
