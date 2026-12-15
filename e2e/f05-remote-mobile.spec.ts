import { expect, test } from "@playwright/test";
import { attachDiagnostics, expectAccessible } from "./helpers";

test.describe("F05: Remote Monitoring & Mobile Companion", () => {
  test("F05-H1, F05-E1 & F05-N1: Fleet switching, offline snapshot, QR pairing, and mobile I/O check", async ({
    page,
  }) => {
    const diag = attachDiagnostics(page);
    await page.goto("/?screen=S11");
    await expectAccessible(page);

    // Offline host snapshot
    await page.getByRole("button", { name: /studio-workstation/i }).click();
    await expect(page.getByText(/studio-workstation is offline/i)).toBeVisible();

    // Mobile local safe I/O check
    await page.getByRole("button", { name: /Run Mobile I\/O Check/i }).click();
    await expect(page.getByText(/Mobile Sandbox I\/O/i)).toBeVisible({ timeout: 3000 });

    // QR Pairing modal + negative validation + happy path
    await page.getByRole("button", { name: /Pair Desktop \/ Mobile/i }).click();
    await expect(page.getByRole("img", { name: /Pairing QR code/i })).toBeVisible();

    await page.getByLabel(/Or pair with an existing host code/i).fill("ab");
    await page.getByRole("button", { name: /Connect Host/i }).click();
    await expect(page.getByText(/Enter a valid pairing code/i)).toBeVisible();

    await page.getByLabel(/Or pair with an existing host code/i).fill("SCU-TEST1234");
    await page.getByRole("button", { name: /Connect Host/i }).click();
    await expect(page.getByRole("button", { name: /Backup-Mini-Server/i })).toBeVisible();

    diag.assertClean();
  });
});
