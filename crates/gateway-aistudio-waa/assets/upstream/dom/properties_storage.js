// WebIDL 属性 getter/setter、布局高度、TrustedTypes 与 Firefox PLDHashTable Storage 代理（拆分自上游 dom.js）
(ctx => {
  'use strict';
  const {
    profile, host, g,
    Object, Array, Date, Number, String, TypeError, Map, Promise, JSON, Math, HostProxy,
    reflectHas, reflectGet, reflectDescriptor, reflectDefine, reflectDelete, reflectOwnKeys, reflectPrototype,
    getters, setters, brands, isA, decode, defaultFor, readValue, create, api,
    childrenOf, brandFor, isElement, connected, detach, insert, tagName, attribute, resolveURL,
    dispatch, liveCollection, isCharacterData, dataOf, textOf, setCharacterData,
    serializeChildren, serializeNode, cookieItems,
  } = ctx;

  Object.assign(getters, {
    '*.parentNode': brand => brand.parent || null,
    '*.parentElement': brand => brand.parent && isElement(brand.parent) ? brand.parent : null,
    '*.childNodes': function (brand) { return liveCollection(this, 'childNodes', 'NodeList', () => childrenOf(brand).slice()); },
    'NodeList.length': brand => brand.items ? brand.items.length : 0,
    'HTMLCollection.length': brand => brand.items ? brand.items.length : 0,
    'CharacterData.length': brand => dataOf(brand).length,
    '*.children': function (brand) { return liveCollection(this, 'children', 'HTMLCollection', () => childrenOf(brand).filter(isElement)); },
    '*.firstChild': brand => childrenOf(brand)[0] || null,
    '*.lastChild': brand => childrenOf(brand)[childrenOf(brand).length - 1] || null,
    '*.firstElementChild': brand => childrenOf(brand).find(isElement) || null,
    '*.lastElementChild': brand => childrenOf(brand).filter(isElement).pop() || null,
    '*.childElementCount': brand => childrenOf(brand).filter(isElement).length,
    '*.isConnected': function () { return connected(this); },
    '*.nextSibling': function (brand) { if (!brand.parent) return null; const list = childrenOf(brandFor(brand.parent)); return list[list.indexOf(this) + 1] || null; },
    '*.previousSibling': function (brand) { if (!brand.parent) return null; const list = childrenOf(brandFor(brand.parent)); return list[list.indexOf(this) - 1] || null; },
    'Document.documentElement': brand => childrenOf(brand).find(isElement) || null,
    'Document.head': brand => { const root = childrenOf(brand).find(isElement); return root ? childrenOf(brandFor(root)).find(node => brandFor(node).tag === 'head') || null : null; },
    'Document.body': brand => { const root = childrenOf(brand).find(isElement); return root ? childrenOf(brandFor(root)).find(node => brandFor(node).tag === 'body') || null : null; },
    '*.ownerDocument': brand => isA(brand.iface, 'Document') ? null : (brand.document || api.singleton('document')),
    'Element.tagName': brand => tagName(brand),
    '*.textContent': brand => isA(brand.iface, 'Document') || isA(brand.iface, 'DocumentType') ? null : textOf(brand),
    'Element.innerHTML': brand => serializeChildren(brand),
    'Element.outerHTML': function () { return serializeNode(this, null); },
    'FontFaceSet.ready': function (brand) { return brand.ready || (brand.ready = Promise.resolve(this)); },
    'Element.localName': brand => brand.tag,
    'Node.baseURI': brand => { if (profile.location) return profile.location.origin + '/'; const encoded = brand.values.baseURI || defaultFor(brand.iface, 'baseURI'); return encoded ? decode(encoded) : undefined; },
    'Node.nodeName': function (brand) { if (isA(brand.iface, 'Element') && brand.tag) return tagName(brand); const encoded = brand.values.nodeName || defaultFor(brand.iface, 'nodeName'); return encoded ? decode(encoded) : undefined; },
    'Element.id': brand => attribute(brand, 'id') || '',
    'Element.className': brand => attribute(brand, 'class') || '',
    'HTMLIFrameElement.contentWindow': function (brand) { if (!brand.contentWindow && connected(this) && host.createIframeWindow) brand.contentWindow = host.createIframeWindow(); return brand.contentWindow || null; },
    'HTMLElement.offsetHeight': function () { return layoutHeight(this); },
    'HTMLIFrameElement.src': brand => resolveURL(attribute(brand, 'src') || ''),
    'Window.length': () => Object.getOwnPropertyNames(g).filter(name => /^\d+$/.test(name)).length,
    'HTMLElement.style': brand => {
      let style = brand.cache.get('style');
      if (!style) {
        style = create('CSSStyleProperties');
        brandFor(style).owner = brand;
        brand.cache.set('style', style);
      }
      return style;
    },
    'HTMLIFrameElement.contentDocument': function (brand) { const window = getters['HTMLIFrameElement.contentWindow'].call(this, brand); return window ? window.document : null; },
    'Event.target': brand => brand.over.target === undefined ? null : brand.over.target,
    'Storage.length': brand => storageKeys(storageArea(brand)).length,
    'Performance.timeOrigin': () => host.timeOrigin,
    'Document.cookie': () => '',
  });

  Object.assign(setters, {
    'HTMLImageElement.src': function (brand, value) { trustedImage(this, brand, String(value)); },
    'HTMLIFrameElement.src': (brand, value) => { (brand.attrs || (brand.attrs = new Map())).set('src', String(value)); },
    'Element.id': (brand, value) => { (brand.attrs || (brand.attrs = new Map())).set('id', String(value)); },
    'CharacterData.data': (brand, value) => setCharacterData(brand, String(value)),
    'Node.nodeValue': (brand, value) => { if (isCharacterData(brand)) setCharacterData(brand, value === null ? '' : String(value)); },
    '*.textContent': function (brand, value) {
      const text = value === null ? '' : String(value);
      if (isCharacterData(brand)) return setCharacterData(brand, text);
      if (isA(brand.iface, 'Document') || isA(brand.iface, 'DocumentType')) return;
      for (const child of childrenOf(brand).slice()) detach(child);
      if (text !== '') insert(this, api.singleton('document').createTextNode(text), null);
    },
    'Element.className': (brand, value) => { (brand.attrs || (brand.attrs = new Map())).set('class', String(value)); },
    'HTMLTextAreaElement.value': (brand, value) => { brand.over.value = String(value).replace(/\r\n?/g, '\n'); },
    'Document.cookie': (brand, value) => {
      const [pair, ...attributes] = String(value).split(';');
      const index = pair.indexOf('=');
      const name = index < 0 ? '' : pair.slice(0, index).trim();
      const content = (index < 0 ? pair : pair.slice(index + 1)).trim();
      let expired = false;
      for (const attr of attributes) {
        const separator = attr.indexOf('=');
        const key = (separator < 0 ? attr : attr.slice(0, separator)).trim().toLowerCase();
        const setting = separator < 0 ? '' : attr.slice(separator + 1).trim();
        if (key === 'max-age' && /^-?\d+$/.test(setting) && Number(setting) <= 0) expired = true;
        if (key === 'expires' && Date.parse(setting) <= Date.now()) expired = true;
      }
      const items = cookieItems();
      const existing = items.find(item => item.name === name);
      if (expired) items.splice(items.indexOf(existing), existing ? 1 : 0);
      else if (existing) existing.value = content;
      else items.push({ name, value: content });
      brand.over.cookie = items.map(item => item.name === '' ? item.value : item.name + '=' + item.value).join('; ');
    },
  });

  const navigationEntries = () => {
    const entry = api.singleton('performance.navigationEntry');
    return entry ? [entry] : [];
  };
  const mediaMatches = text => {
    const match = /^\(\s*(min|max)-(width|height)\s*:\s*([\d.]+)px\s*\)$/.exec(text);
    if (!match) return false;
    const size = match[2] === 'width' ? g.innerWidth : g.innerHeight;
    return match[1] === 'min' ? size >= Number(match[3]) : size <= Number(match[3]);
  };
  const styleOf = element => {
    const brand = brandFor(element);
    const style = brand && brand.cache.get('style');
    return style ? brandFor(style).over : {};
  };
  const pixels = value => { const match = /^([\d.]+)px$/.exec(String(value || '')); return match ? Number(match[1]) : null; };
  const layoutHeight = element => {
    const brand = brandFor(element);
    if (!brand || !connected(element)) return 0;
    const style = styleOf(element);
    if (style.display === 'none') return 0;
    const explicit = pixels(style.height);
    if (explicit !== null) return explicit;
    const elements = childrenOf(brand).filter(isElement);
    if (elements.length) return elements.reduce((sum, child) => sum + layoutHeight(child), 0);
    const text = textOf(brand);
    if (!text) return 0;
    return pixels(style.lineHeight) ?? Math.round((pixels(style.fontSize) || 16) * 1.2);
  };
  const trustedImage = (element, brand, source) => {
    brand.over.src = source;
    brand.over.complete = false;
    const base = api.singleton('location') ? readValue(api.singleton('location'), brandFor(api.singleton('location')), 'href') : '';
    const origin = /^https?:\/\/[^/]+/.exec(base);
    let absolute = source;
    if (/^\/\//.test(source)) absolute = 'https:' + source;
    else if (/^\//.test(source) && origin) absolute = origin[0] + source;
    else if (!/^[a-z][a-z0-9+.-]*:/i.test(source)) absolute = base.replace(/[^/]*([?#].*)?$/, '') + source;
    brand.over.currentSrc = absolute;
    const finish = loaded => {
      brand.over.complete = true;
      const event = create('Event');
      Object.assign(brandFor(event).over, { type: loaded ? 'load' : 'error', timeStamp: host.performanceNow(), isTrusted: true });
      dispatch(element, event);
    };
    if (host.loadImage) host.loadImage(absolute, finish);
    else host.queueTask(0, () => finish(false));
  };
  const trusted = (brand, method, iface, args) => {
    const rule = brand.rules[method];
    if (typeof rule !== 'function') throw new TypeError('Policy ' + readValue(null, brand, 'name') + "'s TrustedTypePolicyOptions did not specify a '" + method + "' member.");
    const value = rule(...args);
    const text = value === undefined || value === null ? '' : String(value);
    const object = create(iface);
    brandFor(object).text = text;
    if (iface === 'TrustedScript') host.trust(object, text);
    return object;
  };
  const keyHash = key => {
    let hash = 0;
    for (let index = 0; index < key.length; index++) hash = Math.imul(0x9E3779B9, ((hash << 5) | (hash >>> 27)) ^ key.charCodeAt(index));
    hash = Math.imul(hash, 0x9E3779B9) >>> 0;
    if (hash < 2) hash = (hash - 2) >>> 0;
    return (hash & ~1) >>> 0;
  };
  const keyTable = log2 => ({ log2, hashes: new Array(2 ** log2).fill(0), keys: new Array(2 ** log2).fill(null), count: 0, removed: 0 });
  const tableSlot = (table, key, hash, adding) => {
    const mask = table.hashes.length - 1;
    const step = (hash & mask) | 1;
    let index = hash >>> (32 - table.log2);
    let removed = -1;
    for (;;) {
      const stored = table.hashes[index];
      if (stored === 0) return adding && removed >= 0 ? removed : index;
      if (stored > 1 && (stored & ~1) >>> 0 === hash && table.keys[index] === key) return index;
      if (adding && removed < 0) {
        if (stored === 1) removed = index;
        else table.hashes[index] = (stored | 1) >>> 0;
      }
      index = (index - step) & mask;
    }
  };
  const tableResize = (table, log2) => {
    const { hashes, keys } = table;
    Object.assign(table, keyTable(log2), { count: table.count });
    const mask = table.hashes.length - 1;
    for (let index = 0; index < hashes.length; index++) {
      if (hashes[index] < 2) continue;
      const hash = (hashes[index] & ~1) >>> 0;
      const step = (hash & mask) | 1;
      let slot = hash >>> (32 - log2);
      while (table.hashes[slot] > 1) {
        table.hashes[slot] = (table.hashes[slot] | 1) >>> 0;
        slot = (slot - step) & mask;
      }
      table.hashes[slot] = hash;
      table.keys[slot] = keys[index];
    }
  };
  const tableAdd = (table, key) => {
    const capacity = table.hashes.length;
    if (table.count + table.removed >= capacity - (capacity >> 2)) tableResize(table, table.log2 + (table.removed >= capacity >> 2 ? 0 : 1));
    let hash = keyHash(key);
    const index = tableSlot(table, key, hash, true);
    if (table.hashes[index] > 1) return;
    if (table.hashes[index] === 1) {
      table.removed--;
      hash = (hash | 1) >>> 0;
    }
    table.hashes[index] = hash;
    table.keys[index] = key;
    table.count++;
  };
  const tableRemove = (table, key) => {
    const index = tableSlot(table, key, keyHash(key), false);
    if (table.hashes[index] < 2) return;
    if (table.hashes[index] & 1) {
      table.hashes[index] = 1;
      table.removed++;
    } else table.hashes[index] = 0;
    table.keys[index] = null;
    table.count--;
    const capacity = table.hashes.length;
    if (table.removed >= capacity >> 2 || (capacity > 8 && table.count <= capacity >> 2)) tableResize(table, Math.max(3, Math.ceil(Math.log2(Math.ceil(table.count * 4 / 3)))));
  };
  const storageArea = brand => {
    const name = brand.area;
    if (!host.storage[name]) {
      const items = new Map();
      const restored = name === 'localStorage' ? profile.localStorage || {} : {};
      for (const key of Object.keys(restored).sort()) items.set(key, String(restored[key]));
      host.storage[name] = { items, table: null, used: 0, snapshot: name === 'localStorage' };
    }
    return host.storage[name];
  };
  const storageTable = area => {
    const now = Date.now();
    if (!area.table || (area.snapshot && now - area.used >= 5000)) {
      area.table = keyTable(3);
      for (const key of area.items.keys()) tableAdd(area.table, key);
    }
    area.used = now;
    return area.table;
  };
  const storageKeys = area => storageTable(area).keys.filter(key => key !== null);
  const storageSet = (area, key, value) => {
    const table = storageTable(area);
    if (!area.items.has(key)) tableAdd(table, key);
    area.items.set(key, value);
  };
  const storageRemove = (area, key) => {
    const table = storageTable(area);
    if (!area.items.has(key)) return;
    tableRemove(table, key);
    area.items.delete(key);
  };
  const domString = value => {
    if (typeof value === 'symbol') throw new TypeError("can't convert symbol to string");
    return String(value);
  };
  const requireArguments = (member, args, count) => {
    if (args.length < count) throw new TypeError(member + ': At least ' + count + (count === 1 ? ' argument' : ' arguments') + ' required, but only ' + args.length + ' passed');
  };
  const hasOwn = (object, key) => reflectDescriptor(object, key) !== undefined;
  function storageProxy(target, brand) {
    const named = key => {
      if (typeof key !== 'string') return false;
      const area = storageArea(brand);
      storageTable(area);
      if (!area.items.has(key) || hasOwn(target, key)) return false;
      const proto = reflectPrototype(target);
      return proto === null || !reflectHas(proto, key);
    };
    const proxy = new HostProxy(target, {
      get(target, key, receiver) {
        return named(key) ? storageArea(brand).items.get(key) : reflectGet(target, key, receiver);
      },
      has(target, key) {
        return named(key) || reflectHas(target, key);
      },
      getOwnPropertyDescriptor(target, key) {
        return named(key) ? { value: storageArea(brand).items.get(key), writable: true, enumerable: true, configurable: true } : reflectDescriptor(target, key);
      },
      defineProperty(target, key, descriptor) {
        if (typeof key !== 'string' || hasOwn(target, key)) return reflectDefine(target, key, descriptor);
        if (!('value' in descriptor) && !('writable' in descriptor)) throw new TypeError("can't define a getter/setter for element '" + JSON.stringify(key) + "' of Storage object");
        storageSet(storageArea(brand), key, domString(descriptor.value));
        return true;
      },
      deleteProperty(target, key) {
        if (!named(key)) return reflectDelete(target, key);
        storageRemove(storageArea(brand), key);
        return true;
      },
      ownKeys(target) {
        return storageKeys(storageArea(brand)).filter(named).concat(reflectOwnKeys(target));
      },
      preventExtensions() {
        throw new TypeError("can't prevent extensions on this object");
      },
    });
    brands.set(proxy, brand);
    return proxy;
  }

  Object.assign(ctx, {
    navigationEntries, mediaMatches, layoutHeight, trustedImage, trusted,
    keyTable, storageArea, storageTable, storageKeys, storageSet, storageRemove,
    domString, requireArguments, storageProxy,
  });
})
