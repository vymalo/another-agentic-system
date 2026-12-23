import { expect, test } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { BASE_URL, badge, errorLine, MOCK_URL, startThread } from "./helpers";

/* The notification level of one thread, on its menu (ADR 0077). */

test("a level that could not be saved says so, and the menu shows the stored one", async ({
  page,
  context,
  request,
}) => {
  // a session of its own, whose deployment sends notifications
  const session = `notify-${uuidv7()}`;
  const on = await request.post(`${MOCK_URL}/__mock/devices?session=${session}`, {
    data: { enabled: true },
  });
  expect(on.ok()).toBe(true);
  await context.addCookies([{ name: "mock-registry", value: session, url: BASE_URL }]);
  await startThread(page, "Fix the redirect loop after signing in");
  await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
  await page.route("**/rpc/procedure.putThreadNotifications", (route) =>
    route.fulfill({
      status: 503,
      contentType: "application/problem+json",
      body: JSON.stringify({ title: "Failure", status: 503, detail: "the store is unavailable" }),
    }),
  );
  const options = page.getByRole("button", { name: "Thread options" });
  await options.click();
  await page.getByRole("menuitemradio", { name: "Nothing" }).click();

  await expect(errorLine(page)).toContainText(
    "Could not save the notification setting: the store is unavailable",
  );
  await options.click();
  await expect(page.getByRole("menuitemradio", { name: "As my setting says" })).toBeChecked();

  // the next save that works takes the line away
  await page.unroute("**/rpc/procedure.putThreadNotifications");
  await page.getByRole("menuitemradio", { name: "Nothing" }).click();
  await expect(errorLine(page)).toHaveCount(0);
});
