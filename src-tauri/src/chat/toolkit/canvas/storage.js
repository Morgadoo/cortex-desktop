// Cortex gives the app a `localStorage` and a `sessionStorage`: in its sandbox the engine's own
// throw. What was stored before is here from the first line; changes are sent to the page around.
;(function (saved) {
  var LIMIT = 5000000
  function make(values, changed) {
    var map = new Map(Object.entries(values))
    var size = 0
    map.forEach(function (v, k) { size += k.length + v.length })
    var api = {
      getItem: function (k) { k = String(k); return map.has(k) ? map.get(k) : null },
      setItem: function (k, v) {
        k = String(k)
        v = String(v)
        var next = size - (map.has(k) ? k.length + map.get(k).length : 0) + k.length + v.length
        if (next > LIMIT && next > size) throw new DOMException('The app has no room left to store this.', 'QuotaExceededError')
        if (map.get(k) === v) return
        map.set(k, v)
        size = next
        changed(map, size)
      },
      removeItem: function (k) {
        k = String(k)
        if (!map.has(k)) return
        size -= k.length + map.get(k).length
        map.delete(k)
        changed(map, size)
      },
      clear: function () {
        if (!map.size) return
        map.clear()
        size = 0
        changed(map, size)
      },
      key: function (i) { var k = Array.from(map.keys())[i]; return k === undefined ? null : k },
    }
    var own = function (p) { return typeof p === 'string' && !(p in api) && p !== 'length' }
    // `localStorage.name` and `Object.keys(localStorage)` work as with the engine's own.
    return new Proxy(api, {
      get: function (_, p) { return p === 'length' ? map.size : own(p) ? (map.has(p) ? map.get(p) : undefined) : api[p] },
      set: function (_, p, v) { if (own(p)) api.setItem(p, v); return true },
      deleteProperty: function (_, p) { if (own(p)) api.removeItem(p); return true },
      has: function (_, p) { return p === 'length' || p in api || map.has(p) },
      ownKeys: function () { return Array.from(map.keys()).filter(own) },
      getOwnPropertyDescriptor: function (_, p) {
        return own(p) && map.has(p) ? { value: map.get(p), writable: true, enumerable: true, configurable: true } : undefined
      },
    })
  }
  // Each change leaves as soon as the code that made it has run, so closing the app right after a
  // click loses nothing. Only a large store that keeps changing waits, at most 300 ms.
  var LARGE = 1000000
  var waiting = null
  var queued = false
  var sentAt = 0
  var sequence = 0
  function send() {
    queued = false
    if (!waiting) return
    var values = Object.fromEntries(waiting)
    waiting = null
    sentAt = Date.now()
    // `sequence` orders the saves of this copy, which may be written out of order.
    parent.postMessage({ jsonrpc: '2.0', method: 'cortex/storage', params: { copy: saved.copy, revision: saved.revision, sequence: ++sequence, values: values } }, '*')
  }
  var told = false
  function changed(map, size) {
    // An older version of the app reads what is saved and writes nothing over it; the page around
    // is told once, to say so.
    if (saved.older) {
      if (!told) parent.postMessage({ jsonrpc: '2.0', method: 'cortex/storage', params: { older: true } }, '*')
      told = true
      return
    }
    waiting = map
    if (queued) return
    queued = true
    var wait = size > LARGE ? sentAt + 300 - Date.now() : 0
    if (wait > 0) setTimeout(send, wait)
    else queueMicrotask(send)
  }
  // The app's own window is closing and asks for what has not left: it arrives before the answer.
  addEventListener('message', function (event) {
    if (event.source !== parent || !event.data || event.data.method !== 'cortex/flush') return
    send()
    parent.postMessage({ jsonrpc: '2.0', method: 'cortex/flushed' }, '*')
  })
  addEventListener('pagehide', send)
  addEventListener('visibilitychange', send)
  Object.defineProperty(window, 'localStorage', { configurable: true, enumerable: true, value: make(saved.values, changed) })
  Object.defineProperty(window, 'sessionStorage', { configurable: true, enumerable: true, value: make({}, function () {}) })
})
