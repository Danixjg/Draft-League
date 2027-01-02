// Smoke test: the app starts, every screen opens from the nav bar, and the
// Riot notice is in the footer on each.
/* global browser, $, $$, expect */

// Every tab; its screen's heading has the same name.
const SCREENS = ['Draft', 'Scout', 'Scrims', 'Replay', 'Settings']

describe('smoke', () => {
  for (const tab of SCREENS) {
    it(`opens ${tab}`, async () => {
      // `button=text` works only on its own, so not after a CSS selector.
      const button = await $('nav[aria-label="Screens"]').$(`button=${tab}`)
      await button.click()
      await expect(button).toHaveAttribute('aria-current', 'page')
      await browser.waitUntil(
        async () => {
          // WebDriver returns the text as shown, and headings are shown in capitals.
          for (const h of await $$('main h1, main h2')) if ((await h.getText()).trim().toLowerCase() === tab.toLowerCase()) return true
          return false
        },
        { timeoutMsg: `${tab}: no heading of that name` },
      )
      await expect($('footer')).toHaveText(expect.stringContaining("isn't endorsed by Riot Games"))
      await expect($('main .error')).not.toBeExisting()
    })
  }
})
