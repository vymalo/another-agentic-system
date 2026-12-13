import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import {
  agentPicker,
  animationsDone,
  aPerson,
  expectNoHorizontalScroll,
  MOCK_URL,
  makeThread,
  openThreadList,
} from "./helpers";
import { call } from "./rpc";

/*
 * Deleting the account (ADR 0098, issue 294): the account menu offers it to a person whose roles hold `account.delete`
 * (the mock's profile `eraser`), the dialog says it cannot be undone and asks for the key typed again, the mock refuses as
 * the orchestrator does (`confirmation_mismatch`, `account_busy`), and an erase that goes through says what was erased and
 * what was not, and leaves by signing out. Each test is a person of its own in the mock.
 */

const dialog = (page: Page) => page.getByRole("alertdialog");

/** Opens the account menu, where it is (a phone keeps it in the thread list sheet). */
async function openAccountMenu(page: Page) {
  await page.goto("/");
  await expect(agentPicker(page)).toBeVisible();
  await openThreadList(page);
  await page.getByRole("button", { name: /^Account: / }).click();
}

async function askToDelete(page: Page) {
  await openAccountMenu(page);
  await page.getByRole("menuitem", { name: "Delete my account" }).click();
  await expect(dialog(page)).toHaveAccessibleName("Delete your account?");
}

const keyField = (page: Page) =>
  dialog(page).getByRole("textbox", { name: /Type the key of your account/ });

test("a person whose roles do not hold account.delete is not offered it", async ({
  page,
}, info) => {
  await aPerson(page, info);
  await openAccountMenu(page);
  await expect(page.getByRole("menu")).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Delete my account" })).toHaveCount(0);
});

test("the dialog warns, takes the focus into its field and sends nothing until a key is typed", async ({
  page,
}, info) => {
  const person = await aPerson(page, info, { me: "eraser" });
  await askToDelete(page);
  const box = dialog(page);
  await expect(box).toContainText("This cannot be undone.");
  await expect(box).toContainText(person.user);
  await expect(keyField(page)).toBeFocused();
  const erase = box.getByRole("button", { name: "Delete my account" });
  await expect(erase).toBeDisabled();
  await keyField(page).fill("x");
  await expect(erase).toBeEnabled();
  await box.getByRole("button", { name: "Cancel" }).click();
  await expect(box).toBeHidden();
  await expectNoHorizontalScroll(page);
});

test("a key that is not the account's is refused in words, the field is marked and keeps the focus", async ({
  page,
}, info) => {
  await aPerson(page, info, { me: "eraser" });
  await askToDelete(page);
  await keyField(page).fill("someone-else@example.com");
  await dialog(page).getByRole("button", { name: "Delete my account" }).click();
  await expect(dialog(page).getByRole("alert")).toHaveText(
    "That is not the key of your account. Nothing was erased.",
  );
  await expect(keyField(page)).toHaveAttribute("aria-invalid", "true");
  await expect(keyField(page)).toBeFocused();
});

test("a thread that works refuses the erase in the server's words, and nothing was erased", async ({
  page,
}, info) => {
  const person = await aPerson(page, info, { me: "eraser" });
  const id = await makeThread(person, "slow account busy");
  await askToDelete(page);
  await keyField(page).fill(person.user);
  await dialog(page).getByRole("button", { name: "Delete my account" }).click();
  await expect(dialog(page).getByRole("alert")).toContainText("stop them");
  expect((await call(page.request, "getThread", { threadId: id })).status()).toBe(200);
});

test("an erase says what went and what did not, the operator's note, and leaves", async ({
  page,
}, info) => {
  const person = await aPerson(page, info, { me: "eraser" });
  const session = person.cookie.split("=")[1];
  const note = await page.request.post(`${MOCK_URL}/__mock/account?session=${session}`, {
    data: { identityNote: "Delete your account at the identity provider." },
  });
  expect(note.ok()).toBe(true);
  const id = await makeThread(person, "echo account erase me");
  await askToDelete(page);
  await keyField(page).fill(person.user);
  await dialog(page).getByRole("button", { name: "Delete my account" }).click();
  const done = dialog(page);
  await expect(done).toHaveAccessibleName("Your account is deleted");
  await expect(done).toContainText("1 chat was erased.");
  await expect(done).toContainText("Not erased:");
  await expect(done).toContainText("Backups of the service");
  await expect(done).toContainText("Your account at the identity provider.");
  await expect(done).toContainText("Delete your account at the identity provider.");
  await expect(done.getByRole("button", { name: "Sign out" })).toBeFocused();
  // the key the person typed is not left in the page
  await expect(done.locator("input")).toHaveCount(0);
  // the account is gone: its thread is a 404
  expect((await call(page.request, "getThread", { threadId: id })).status()).toBe(404);
  // with no sign-in to end the way out is the start page
  await done.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/$/);
});

for (const scheme of ["light", "dark"] as const) {
  test(`the dialog has no accessibility violation (${scheme})`, async ({ page }, info) => {
    await page.emulateMedia({ colorScheme: scheme });
    const person = await aPerson(page, info, { me: "eraser" });
    // an account with nothing left is a 404 in the mock, as on the orchestrator: give it a chat
    await makeThread(person, "echo account axe");
    await askToDelete(page);
    await animationsDone(page);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations).toEqual([]);
    await keyField(page).fill("not-the-key");
    await dialog(page).getByRole("button", { name: "Delete my account" }).click();
    await expect(dialog(page).getByRole("alert")).toBeVisible();
    // the button comes back from its waiting state with a transition: read its colours at rest
    await animationsDone(page);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    await keyField(page).fill(person.user);
    await dialog(page).getByRole("button", { name: "Delete my account" }).click();
    await expect(dialog(page)).toHaveAccessibleName("Your account is deleted");
    // the confirmation is a dialog of its own that fades in: a contrast read mid-fade is of a colour never at rest
    await animationsDone(page);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });
}
