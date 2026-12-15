import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F04: Hardware S.M.A.R.T. Self-Test", () => {
  test("F04-H1 & F04-E1: NVMe short self-test passes and USB bridge disables start", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S08&driveIndex=0");

    await expect(page.getByText(/NVMe Device Self-Test mapping active/i)).toBeVisible();
    await expectAccessible(page);

    await page.getByRole("button", { name: /Start short Self-Test/i }).click();
    await expect(page.getByText(/State: PASSED/i)).toBeVisible({ timeout: 5000 });

    // USB bridge restriction
    await page.goto("/?screen=S08&driveIndex=2");
    await expect(page.getByText(/S\.M\.A\.R\.T\. commands blocked by USB bridge/i)).toBeVisible();
    await expect(page.getByRole("button", { name: /Start short Self-Test/i })).toBeDisabled();

    diag.assertClean();
  });
});
