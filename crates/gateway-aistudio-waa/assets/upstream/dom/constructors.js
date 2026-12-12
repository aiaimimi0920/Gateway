// WebIDL 迭代协议、URL 访问器、平台构造器表与成员索引收口（拆分自上游 dom.js）
(ctx => {
  'use strict';
  const {
    shape, host,
    Object, Boolean, Date, Number, String, TypeError, RangeError, Symbol, Uint8Array,
    getters, setters, methods, constructors, ES, create, api,
    brandFor, newSignal,
    domExceptionCodes, bytesOf, utf8Encode, blobFromParts, blobParts, headerList, newHeaders,
    pairsOf, pairIterator, parseQuery, newParams, urlFields, parseURLRecord, newURL, setURLField,
    eventInit, elementFor,
  } = ctx;

  for (const info of shape.interfaces) {
    if (ES.has(info.n) || !info.pr.some(entry => entry.n === '@@iterator' && entry.fn === 'entries')) continue;
    const iface = info.n;
    methods[iface + '.entries'] = brand => pairIterator(iface, brand, 'key+value');
    methods[iface + '.keys'] = brand => pairIterator(iface, brand, 'key');
    methods[iface + '.values'] = brand => pairIterator(iface, brand, 'value');
    methods[iface + '.forEach'] = function (brand, [callback, thisArg]) {
      if (typeof callback !== 'function') throw new TypeError(iface + '.forEach: Argument 1 is not callable.');
      for (let index = 0; index < pairsOf(iface, brand).length; index++) {
        const [key, value] = pairsOf(iface, brand)[index];
        callback.call(thisArg, value, key, this);
      }
    };
  }
  for (const field of urlFields) {
    getters['URL.' + field] = brand => brand.url[field];
    if (field !== 'origin') setters['URL.' + field] = (brand, value) => setURLField(brand, field, value);
  }
  getters['URL.searchParams'] = brand => brand.params;
  getters['URLSearchParams.size'] = brand => brand.list.length;
  getters['PerformanceObserver.supportedEntryTypes:static'] = () => ['event', 'first-input', 'largest-contentful-paint', 'mark', 'measure', 'navigation', 'paint', 'resource'];
  getters['PushManager.supportedContentEncodings:static'] = () => Object.freeze(['aes128gcm']);
  getters['Notification.permission:static'] = () => 'default';
  getters['Notification.maxActions:static'] = () => 2;

  Object.assign(constructors, {
    URL: args => {
      if (args.length < 1) throw new TypeError('URL constructor: At least 1 argument required, but only 0 passed');
      const [record, text] = parseURLRecord(args[0], args[1]);
      if (record === null) throw new TypeError('URL constructor: ' + text + ' is not a valid URL.');
      return newURL(record);
    },
    URLSearchParams: ([init]) => {
      if (init === undefined) return newParams([], null);
      if (init === null || (typeof init !== 'object' && typeof init !== 'function')) {
        const text = String(init);
        return newParams(parseQuery(text.startsWith('?') ? text.slice(1) : text), null);
      }
      if (typeof init[Symbol.iterator] !== 'function') return newParams(Object.keys(init).map(name => [name, String(init[name])]), null);
      return newParams([...init].map(pair => {
        const items = [...pair];
        if (items.length !== 2) throw new TypeError('URLSearchParams constructor: Expected 2 items in pair but got ' + items.length);
        return [String(items[0]), String(items[1])];
      }), null);
    },
    Event: ([type, init]) => { if (type === undefined) throw new TypeError('Event constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('Event'), type, init); },
    CustomEvent: ([type, init]) => { if (type === undefined) throw new TypeError('CustomEvent constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('CustomEvent'), type, init); },
    UIEvent: ([type, init]) => { if (type === undefined) throw new TypeError('UIEvent constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('UIEvent'), type, init); },
    MouseEvent: ([type, init]) => { if (type === undefined) throw new TypeError('MouseEvent constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('MouseEvent'), type, init); },
    KeyboardEvent: ([type, init]) => { if (type === undefined) throw new TypeError('KeyboardEvent constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('KeyboardEvent'), type, init); },
    FocusEvent: ([type, init]) => { if (type === undefined) throw new TypeError('FocusEvent constructor: At least 1 argument required, but only 0 passed'); return eventInit(create('FocusEvent'), type, init); },
    HTMLImageElement: () => elementFor(api.singleton('document'), 'img'),
    Image: () => elementFor(api.singleton('document'), 'img'),
    IntersectionObserver: ([callback, options]) => {
      if (callback === undefined) throw new TypeError('IntersectionObserver constructor: At least 1 argument required, but only 0 passed');
      if (typeof callback !== 'function') throw new TypeError('IntersectionObserver constructor: Argument 1 is not callable.');
      const observer = create('IntersectionObserver');
      const brand = brandFor(observer);
      Object.assign(brand, { callback, targets: [] });
      Object.assign(brand.over, { root: options && options.root !== undefined ? options.root : null, rootMargin: '0px 0px 0px 0px', scrollMargin: '0px 0px 0px 0px', thresholds: Object.freeze([0]) });
      return observer;
    },
    Audio: () => elementFor(api.singleton('document'), 'audio'),
    Option: () => elementFor(api.singleton('document'), 'option'),
    DOMException: ([message, name]) => {
      const error = create('DOMException');
      const kind = name === undefined ? 'Error' : String(name);
      Object.assign(brandFor(error).over, { message: message === undefined ? '' : String(message), name: kind, code: domExceptionCodes[kind] || 0 });
      return error;
    },
    Blob: ([parts, options]) => blobFromParts('Blob', blobParts('Blob', parts), options && options.type),
    File: ([parts, name, options]) => {
      const file = blobFromParts('File', blobParts('File', parts), options && options.type);
      Object.assign(brandFor(file).over, { name: String(name), lastModified: options && options.lastModified !== undefined ? Number(options.lastModified) : Date.now(), webkitRelativePath: '' });
      return file;
    },
    Response: ([body, init]) => {
      const response = create('Response');
      const brand = brandFor(response);
      const headers = newHeaders(init && init.headers);
      if (body !== undefined && body !== null) {
        const raw = bytesOf(body);
        const blob = brandFor(body);
        brand.bytes = raw || (blob && blob.bytes) || utf8Encode(String(body));
        if (!raw && !(blob && blob.bytes) && !headerList(headers).some(([name]) => name === 'content-type')) headerList(headers).push(['content-type', 'text/plain;charset=UTF-8']);
      }
      const status = init && init.status !== undefined ? Number(init.status) : 200;
      Object.assign(brand.over, { headers, status, ok: status >= 200 && status < 300, statusText: init && init.statusText !== undefined ? String(init.statusText) : '', type: 'default', url: '', redirected: false, bodyUsed: false });
      return response;
    },
    Headers: ([init]) => newHeaders(init),
    TextEncoder: () => create('TextEncoder'),
    TextDecoder: ([label, options]) => {
      const encoding = host.encodingName(label === undefined ? 'utf-8' : String(label));
      if (encoding === '') throw new RangeError("TextDecoder constructor: The given encoding '" + String(label).trim() + "' is not supported.");
      const decoder = create('TextDecoder');
      Object.assign(brandFor(decoder).over, { encoding, fatal: Boolean(options && options.fatal), ignoreBOM: Boolean(options && options.ignoreBOM) });
      brandFor(decoder).state = { pending: [] };
      return decoder;
    },
    AbortController: () => {
      const controller = create('AbortController');
      brandFor(controller).over.signal = newSignal();
      return controller;
    },
  });

  ctx.finalize();
})
