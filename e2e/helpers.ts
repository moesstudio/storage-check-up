import AxeBuilder from "@axe-core/playwright";
import { expect, type Page } from "@playwright/test";

export function attachDiagnostics(page: Page) {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  const serverErrors: string[] = [];

  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });
  page.on("response", (res) => {
    if (res.status() >= 500) serverErrors.push(`${res.status()} ${res.url()}`);
  });

  return {
    assertClean() {
      expect(consoleErrors, "Console errors should be empty").toEqual([]);
      expect(pageErrors, "Page errors should be empty").toEqual([]);
      expect(serverErrors, "5xx responses should be empty").toEqual([]);
    },
  };
}

export async function expectAccessible(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa"])
    .analyze();
  const severe = results.violations.filter(
    (v) => v.impact === "critical" || v.impact === "serious"
  );
  expect(severe, `Serious/critical a11y issues: ${JSON.stringify(severe, null, 2)}`).toEqual([]);
}
