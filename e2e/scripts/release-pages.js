// Answer the requests for later pages of Explore that the fake appview is
// holding (seeded with "holdPages"), and any made after.
const response = http.post('http://127.0.0.1:8787/fake/pages', { body: '' })
if (response.status !== 204) {
  throw new Error('Releasing pages failed: ' + response.status + ' ' + response.body)
}
