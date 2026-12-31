// Check that COUNT creates have asked the fake appview to post them to
// iNaturalist.
const response = http.get('http://127.0.0.1:8787/fake/state')
if (response.status !== 200) {
  throw new Error('Reading the fake appview failed: ' + response.status + ' ' + response.body)
}
const crossposted = JSON.parse(response.body).crossposted
if (crossposted.length !== Number(COUNT)) {
  throw new Error('Expected ' + COUNT + ' posted to iNaturalist, found ' + crossposted.length)
}
