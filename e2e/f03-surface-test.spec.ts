import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F03: Surface read test & destructive guards", () => {
  test("F03-H1 & F03-N1: Safe Read Check controls and typed serial confirmation guard", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S07&driveIndex=1");
    await expectAccessible(page);

    // Start Safe Read Check, Pause, Resume, Abort
    await page.getByRole("button", { name: /Run Safe Read Check/i }).click();
    await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
    await page.getByRole("button", { name: "Pause" }).click();
    await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
    await page.getByRole("button", { name: "Abort" }).click();
    await expect(page.getByText(/Status: ABORTED/i)).toBeVisible();

    // Select destructive mode and verify typed serial_last4 guard (219A)
    await page.getByRole("button", { name: /Write Verification/i }).click();
    await page.getByRole("button", { name: /Start Destructive Test/i }).click();
    const confirmBtn = page.getByRole("button", { name: /Erase & Start Test/i });
    await expect(confirmBtn).toBeDisabled();

    await page.getByLabel(/Last 4 characters of serial/i).fill("0000");
    await expect(confirmBtn).toBeDisabled();

    await page.getByLabel(/Last 4 characters of serial/i).fill("219A");
    await expect(confirmBtn).toBeEnabled();
    await confirmBtn.click();
    await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();

    diag.assertClean();
  });

  test("F03-E1: Boot drive blocks destructive surface modes", async ({ page }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S07&driveIndex=0");
    await expect(page.getByText(/Blocked on active boot volume/i).first()).toBeVisible();
    diag.assertClean();
  });
});
