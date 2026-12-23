// A download link works in an app: its sandbox cannot download, so the file goes to the page
// around, which asks the person where to save it (change `app-downloads`).
;(function () {
  var blobs = new Map()
  var make = URL.createObjectURL.bind(URL)
  var drop = URL.revokeObjectURL.bind(URL)
  // Kept by address, because apps revoke it right after the click.
  URL.createObjectURL = function (object) {
    var url = make(object)
    if (object instanceof Blob) blobs.set(url, object)
    return url
  }
  URL.revokeObjectURL = function (url) {
    blobs.delete(url)
    drop(url)
  }
  /** The file a `data:` address holds, decoded here because a link's click cannot wait. */
  function fromData(url) {
    var comma = url.indexOf(',')
    if (url.slice(0, 5) !== 'data:' || comma < 0) return null
    var body = new TextEncoder().encode(url.slice(comma + 1))
    var bytes = []
    for (var i = 0; i < body.length; i++) {
      var hex = body[i] === 37 ? String.fromCharCode(body[i + 1], body[i + 2]) : ''
      if (/^[0-9a-f]{2}$/i.test(hex)) {
        bytes.push(parseInt(hex, 16))
        i += 2
      } else bytes.push(body[i])
    }
    var file = new Uint8Array(bytes)
    if (!/;base64$/i.test(url.slice(0, comma))) return new Blob([file])
    try {
      var text = atob(new TextDecoder().decode(file))
      return new Blob([Uint8Array.from(text, function (c) { return c.charCodeAt(0) })])
    } catch (e) {
      return null
    }
  }
  /** Sends the file a download link points at; false when it is not one of the app's own. */
  function offer(link) {
    if (!link.hasAttribute('download')) return false
    var file = blobs.get(link.href) || fromData(link.href)
    if (!file) return false
    var name = link.getAttribute('download')
    file.arrayBuffer().then(function (bytes) {
      parent.postMessage({ jsonrpc: '2.0', method: 'cortex/download', params: { name: name, bytes: bytes } }, '*', [bytes])
    })
    return true
  }
  // The page around takes a file only from the app that has the focus, and a press on a button
  // does not move the focus here while the page around holds it: it lets go when told the
  // pointer is here.
  var toldAt = 0
  addEventListener('mousemove', tell, true)
  addEventListener('mouseover', tell, true)
  function tell() {
    if (Date.now() - toldAt < 200) return
    toldAt = Date.now()
    parent.postMessage({ jsonrpc: '2.0', method: 'cortex/pointer' }, '*')
  }
  // Links in the page: after the app's own listeners, which may cancel the click.
  addEventListener('click', function (event) {
    var link = event.target.closest && event.target.closest('a[download]')
    if (link && !event.defaultPrevented && offer(link)) event.preventDefault()
  })
  // Links made by script and never put in the page, whose clicks reach no listener above.
  var click = HTMLElement.prototype.click
  HTMLAnchorElement.prototype.click = function () {
    if (this.isConnected || !offer(this)) click.call(this)
  }
  var dispatch = EventTarget.prototype.dispatchEvent
  HTMLAnchorElement.prototype.dispatchEvent = function (event) {
    var go = dispatch.call(this, event)
    if (go && event.type === 'click' && !this.isConnected) offer(this)
    return go
  }
})()
