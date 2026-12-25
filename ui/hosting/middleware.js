// The password in front of the web version on Vercel (specs/12-web.md). Vercel runs this
// before every file it serves, the match data included: there is no list of paths to get
// wrong. The browser asks for the password once and sends it along from then on.

/** Shorter than this is a mistake, not a password. */
const SHORTEST = 12

export default async function middleware(request) {
  const password = process.env.SITE_PASSWORD ?? ''
  if (password.length < SHORTEST) return refuse(503, 'Closed: no password is set.')
  if (await same(given(request), password)) {
    // What `next()` of @vercel/functions answers: go on to the file.
    return new Response(null, { headers: { 'x-middleware-next': '1' } })
  }
  return refuse(401, 'Please enter the password you were given. The name can be anything.', {
    'www-authenticate': 'Basic realm="Breaking League", charset="UTF-8"',
  })
}

function refuse(status, text, headers = {}) {
  return new Response(text, { status, headers: { 'cache-control': 'no-store', 'content-type': 'text/plain; charset=utf-8', ...headers } })
}

/** The password of a `Basic` header; empty when there is none. */
function given(request) {
  const [scheme, code] = (request.headers.get('authorization') ?? '').split(' ')
  if (scheme?.toLowerCase() !== 'basic' || !code) return ''
  try {
    const text = new TextDecoder().decode(Uint8Array.from(atob(code), (c) => c.charCodeAt(0)))
    const colon = text.indexOf(':')
    return colon < 0 ? '' : text.slice(colon + 1)
  } catch {
    return ''
  }
}

/** Compares digests, so the time it takes tells nothing about the password. */
async function same(a, b) {
  const digest = async (text) => new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)))
  const [x, y] = await Promise.all([digest(a), digest(b)])
  return x.reduce((different, byte, i) => different | (byte ^ y[i]), 0) === 0
}
