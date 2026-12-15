import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F06: Export full diagnostic report", () => {
  test("F06-H1, F06-E1 & F06-N1: Serial masking default, format switching, save toast, and error state", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S12");
    await expectAccessible(page);

    const maskCheckbox = page.getByRole("checkbox", { name: /Mask serial numbers/i });
    await expect(maskCheckbox).toBeChecked();
    await expect(page.getByText(/\*\*\*\*A02E/)).toBeVisible();

    await page.getByRole("button", { name: "JSON Bundle" }).click();
    await expect(page.getByText(/"serials_masked": true/)).toBeVisible();

    await page.getByRole("button", { name: /Save Diagnostic Report/i }).click();
    await expect(
      page.getByText(/Diagnostic report saved\. Serial numbers masked for safe sharing\./i)
    ).toBeVisible();

    // Unmask serials (F06-E1)
    await maskCheckbox.uncheck();
    await expect(page.getByText(/04C0A061223BA02E/)).toBeVisible();

    // Error state (F06-N1)
    await page.goto("/?screen=S12&state=error");
    await expect(page.getByText(/Export write error/i)).toBeVisible();

    diag.assertClean();
  });
});
