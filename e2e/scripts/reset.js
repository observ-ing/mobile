// Reset the fake appview (fake-appview/) to the seed in SEED, a JSON
// string, or to its sample occurrences when SEED is unset.
const seed = typeof SEED === 'undefined' ? '' : SEED
const response = http.post('http://127.0.0.1:8787/fake/reset', {
  headers: { 'Content-Type': 'application/json' },
  body: seed,
})
if (response.status !== 204) {
  throw new Error('Resetting the fake appview failed: ' + response.status + ' ' + response.body)
}
