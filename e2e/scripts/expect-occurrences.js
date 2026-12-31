// Check that the fake appview holds COUNT occurrences, indexed or not.
const response = http.get('http://127.0.0.1:8787/fake/state')
if (response.status !== 200) {
  throw new Error('Reading the fake appview failed: ' + response.status + ' ' + response.body)
}
const state = JSON.parse(response.body)
const count = state.indexed.length + state.held.length
if (count !== Number(COUNT)) {
  throw new Error('Expected ' + COUNT + ' occurrences, found ' + count + ': ' + response.body)
}
