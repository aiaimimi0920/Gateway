// WebIDL 接口、原型链、Window 全局对象与单例表安装（拆分自上游 dom.js）
((...parts) => function installDOM(shape, profile, host) {
  'use strict';
  const g = globalThis;
  const {
    Object, Function, Array, Boolean, Date, Number, String, RegExp, Error, TypeError, RangeError,
    BigInt, Map, Set, WeakMap, Promise, Symbol, Reflect, Proxy: HostProxy, JSON, Math,
    Uint8Array, Uint8ClampedArray, Int8Array, ArrayBuffer, DataView, parseInt,
  } = g;
  const {
    has: reflectHas,
    get: reflectGet,
    getOwnPropertyDescriptor: reflectDescriptor,
    defineProperty: reflectDefine,
    deleteProperty: reflectDelete,
    ownKeys: reflectOwnKeys,
    getPrototypeOf: reflectPrototype,
  } = Reflect;
  const iteratorPrototype = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));
  const markNative = host.markNative;
  const native = (fn, name, sourceName) => {
    Object.defineProperty(fn, 'name', { configurable: true, value: name });
    markNative(fn, 'function ' + sourceName + '() {\n    [native code]\n}');
    return fn;
  };
  const nativeFunction = (name, fn) => native(fn, name, name);
  const hostGlobals = host.globals || {};
  const getters = {};
  const setters = {};
  const methods = {};
  const constructors = {};
  const brands = host.brands;
  const realmName = host.realm;
  const topRealm = host.topRealm || null;
  const ES = new Set([
    'Object', 'Function', 'Array', 'Boolean', 'Date', 'Number', 'String', 'RegExp',
    'Error', 'InternalError', 'AggregateError', 'EvalError', 'RangeError', 'ReferenceError',
    'SuppressedError', 'SyntaxError', 'TypeError', 'URIError', 'ArrayBuffer', 'SharedArrayBuffer',
    'Int8Array', 'Uint8Array', 'Int16Array', 'Uint16Array', 'Int32Array', 'Uint32Array',
    'Float32Array', 'Float64Array', 'Uint8ClampedArray', 'BigInt64Array', 'BigUint64Array',
    'Float16Array', 'BigInt', 'Map', 'Set', 'WeakMap', 'WeakSet', 'DataView', 'Symbol',
    'Promise', 'Proxy', 'FinalizationRegistry', 'WeakRef', 'Iterator', 'DisposableStack',
    'AsyncDisposableStack',
  ]);
  const infos = Object.create(null);
  const protos = Object.create(null);
  const ctors = Object.create(null);
  const parentOf = Object.create(null);
  const singletons = Object.create(null);
  const getterCache = new Map();
  const promiseMembers = new Set(shape.promises || []);
  // overloaded 是参数不足时按重载报错的方法
  const overloaded = new Set(['Window.postMessage']);
  const pending = () => new Promise(() => {});
  const define = Object.defineProperty;
  const keyOf = name => name.startsWith('@@') ? Symbol[name.slice(2)] : name;
  const has = (flags, flag) => flags.indexOf(flag) >= 0;
  const setLength = (fn, length) => define(fn, 'length', { configurable: true, value: length });
  const errorClass = text => {
    const match = /^(\w+): ([\s\S]*)$/.exec(text || '');
    const type = match && typeof g[match[1]] === 'function' ? g[match[1]] : TypeError;
    return [type, match ? match[2] : text];
  };
  const throwCaptured = text => {
    const [type, message] = errorClass(text);
    if (type === g.DOMException || (match => match && /Error$/.test(match[1]) && typeof g[match[1]] !== 'function')(/^(\w+): /.exec(text))) {
      const name = /^(\w+): /.exec(text)[1];
      throw new g.DOMException(message, name);
    }
    throw new type(message);
  };
  const isA = host.isA;
  const brandCheck = host.brandCheck;
  const brandError = (iface, member) => {
    return new TypeError("'" + member + "' called on an object that does not implement interface " + iface + '.');
  };
  const brandOf = (self, iface, member) => {
    const brand = brandCheck(self, iface);
    if (!brand) throw brandError(iface, member);
    return brand;
  };
  const resolveRef = path => {
    if (path.startsWith('top.')) return (topRealm || api).singleton(path.slice(4));
    return api.singleton(path.startsWith('frame.') ? path.slice(6) : path);
  };
  const decode = encoded => {
    switch (encoded.t) {
      case 'u': return undefined;
      case 'null': return null;
      case 's': case 'b': return encoded.v;
      case 'n': return typeof encoded.v === 'string' ? Number(encoded.v) : encoded.v;
      case 'bigint': return BigInt(encoded.v);
      case 'sym': return Symbol(encoded.v);
      case 'a': return encoded.v.map(decode);
      case 'ref': return resolveRef(encoded.v);
      case 'f': return nativeFunction(encoded.v, function () {});
      case 'o': return infos[encoded.k] || infos[encoded.c] ? create(infos[encoded.k] ? encoded.k : encoded.c) : plainObject(encoded.c);
      case 'throw': return throwCaptured(encoded.v);
      default: return undefined;
    }
  };
  const plainObject = tag => {
    if (tag === 'Array') return [];
    const object = {};
    if (tag && tag !== 'Object') define(object, Symbol.toStringTag, { configurable: true, value: tag });
    return object;
  };
  const defaultFor = (iface, name) => {
    for (let current = iface; current; current = parentOf[current]) {
      const values = shape.defaults[current];
      if (values && Object.prototype.hasOwnProperty.call(values, name)) return values[name];
    }
    return undefined;
  };
  const coerceLike = (encoded, value) => {
    if (!encoded) return value;
    if (encoded.t === 's') return value === null ? '' : String(value);
    if (encoded.t === 'n') return Number(value);
    if (encoded.t === 'b') return Boolean(value);
    return value;
  };
  // memberTables 是安装完成后按接口与成员名索引的特殊 getter 与方法表
  let memberTables = null;
  const memberTable = table => {
    const result = Object.create(null);
    for (const key of Object.keys(table)) {
      const dot = key.indexOf('.');
      const iface = key.slice(0, dot);
      (result[iface] || (result[iface] = Object.create(null)))[key.slice(dot + 1)] = table[key];
    }
    return result;
  };
  const lookupMember = (table, indexed, declared, iface, name) => {
    if (indexed === null) return (declared && table[declared + '.' + name]) || table[iface + '.' + name] || table['*.' + name];
    const own = declared && indexed[declared];
    const exact = indexed[iface];
    const any = indexed['*'];
    return (own && own[name]) || (exact && exact[name]) || (any && any[name]);
  };
  const readValue = (self, brand, name, declared) => {
    if (name in brand.over) return brand.over[name];
    const cached = brand.cache.get(name);
    if (cached !== undefined) return cached;
    const special = lookupMember(getters, memberTables && memberTables.getters, declared, brand.iface, name);
    if (special) return special.call(self, brand);
    const encoded = Object.prototype.hasOwnProperty.call(brand.values, name) ? brand.values[name] : defaultFor(brand.iface, name);
    if (encoded === undefined) return undefined;
    const value = decode(encoded);
    if (encoded.t === 'o' || encoded.t === 'a' || encoded.t === 'f' || stableValue(encoded, name, value)) brand.cache.set(name, value);
    return value;
  };
  const stableValue = (encoded, name, value) => {
    if (value === undefined || memberTables === null || name in memberTables.special) return false;
    switch (encoded.t) {
      case 's': case 'b': case 'n': case 'null': case 'bigint': return true;
      case 'ref':
        if (encoded.v.startsWith('top.')) return (topRealm || api).stableSingleton(encoded.v.slice(4));
        return api.stableSingleton(encoded.v.startsWith('frame.') ? encoded.v.slice(6) : encoded.v);
      default: return false;
    }
  };
  const exposed = host.exposed;
  const read = (self, brand, name, declared) => exposed(readValue(self, brand, name, declared));
  const write = (self, brand, name, value, declared) => {
    const special = (declared && setters[declared + '.' + name]) || setters[brand.iface + '.' + name] || setters['*.' + name];
    if (special) return special.call(self, brand, value);
    if (/^on[a-z]+$/.test(name) && !brand.owner) return ctx.setEventHandler(brand, name, value);
    const encoded = Object.prototype.hasOwnProperty.call(brand.values, name) ? brand.values[name] : defaultFor(brand.iface, name);
    brand.over[name] = coerceLike(encoded, value);
    brand.cache.delete(name);
    if (brand.owner) (brand.owner.attrs || (brand.owner.attrs = new Map())).set('style', ctx.inlineStyle(brand));
  };
  const invoke = (self, brand, iface, name, args) => {
    const implementation = lookupMember(methods, memberTables && memberTables.methods, null, iface, name);
    return implementation ? implementation.call(self, brand, args) : undefined;
  };
  const makeGetter = (iface, entry) => {
    const cacheKey = 'g:' + iface + ':' + entry.n;
    if (getterCache.has(cacheKey)) return getterCache.get(cacheKey);
    const name = entry.n;
    const promise = promiseMembers.has(iface + '.' + name + ':get');
    const getter = promise
      ? Object.getOwnPropertyDescriptor({ get [name]() { const self = this == null ? g : this; const brand = brandCheck(self, iface); if (!brand) return Promise.reject(brandError(iface, entry.g)); const value = read(self, brand, name, iface); return host.kindOf(value) === 'Promise' ? value : pending(); } }, name).get
      : Object.getOwnPropertyDescriptor({ get [name]() { const self = this == null ? g : this; return read(self, brandOf(self, iface, entry.g), name, iface); } }, name).get;
    native(getter, entry.g, name);
    setLength(getter, entry.gl || 0);
    getterCache.set(cacheKey, getter);
    return getter;
  };
  const makeSetter = (iface, entry) => {
    const cacheKey = 's:' + iface + ':' + entry.n;
    if (getterCache.has(cacheKey)) return getterCache.get(cacheKey);
    const name = entry.n;
    const setter = Object.getOwnPropertyDescriptor({ set [name](value) { const self = this == null ? g : this; write(self, brandOf(self, iface, entry.s), name, value, iface); } }, name).set;
    native(setter, entry.s, name);
    setLength(setter, entry.sl === undefined ? 1 : entry.sl);
    getterCache.set(cacheKey, setter);
    return setter;
  };
  const arityError = (iface, member, entry, args) => {
    const required = entry.nat === false ? 0 : entry.l || 0;
    if (args.length >= required) return null;
    if (overloaded.has(iface + '.' + member)) return new TypeError(iface + '.' + member + ': ' + args.length + ' is not a valid argument count for any overload.');
    return new TypeError(iface + '.' + member + ': At least ' + required + (required === 1 ? ' argument' : ' arguments') + ' required, but only ' + args.length + ' passed');
  };
  const makeStaticGetter = (iface, entry) => {
    const name = entry.n;
    const getter = Object.getOwnPropertyDescriptor({ get [name]() { const implementation = getters[iface + '.' + name + ':static']; return implementation ? implementation() : undefined; } }, name).get;
    native(getter, entry.g, name);
    setLength(getter, entry.gl || 0);
    return getter;
  };
  const makeStatic = (iface, entry) => {
    const member = entry.n;
    const method = ({ [member](...args) {
      const error = arityError(iface, member, entry, args);
      if (error) throw error;
      const implementation = methods[iface + '.' + member + ':static'];
      return implementation ? implementation.call(this, null, args) : undefined;
    } })[member];
    nativeFunction(entry.fn || member, method);
    setLength(method, entry.l || 0);
    return method;
  };
  const makeMethod = (iface, entry) => {
    const name = entry.n;
    if (name === '@@iterator' && entry.fn === 'values') return Array.prototype.values;
    if (name === '@@iterator' && entry.fn === 'entries') return makeMethod(iface, { n: 'entries', f: entry.f, k: 'm', l: 0, fn: 'entries', nat: true });
    const cacheKey = 'm:' + iface + ':' + name;
    if (name === 'entries' && getterCache.has(cacheKey)) return getterCache.get(cacheKey);
    const key = keyOf(name);
    const member = typeof key === 'symbol' ? entry.fn : name;
    const promise = promiseMembers.has(iface + '.' + name);
    const arity = args => arityError(iface, member, entry, args);
    const method = promise
      ? ({ [member](...args) { const self = this == null ? g : this; const brand = brandCheck(self, iface); if (!brand) return Promise.reject(brandError(iface, member)); const error = arity(args); if (error) return Promise.reject(error); const value = invoke(self, brand, iface, member, args); return value === undefined ? pending() : value; } })[member]
      : ({ [member](...args) { const self = this == null ? g : this; const brand = brandOf(self, iface, member); const error = arity(args); if (error) throw error; return invoke(self, brand, iface, member, args); } })[member];
    nativeFunction(entry.fn || member, method);
    setLength(method, entry.l || 0);
    if (name === 'entries') getterCache.set(cacheKey, method);
    return method;
  };
  const installable = entry => keyOf(entry.n) !== undefined && !entry.err && (entry.k === 'v' || entry.k === 'm' || entry.k === 'a' || (entry.k === 'i' && entry.n === 'constructor'));
  const entryDescriptor = (target, iface, entry, ctor) => {
    const flags = entry.f || '';
    const configurable = has(flags, 'c'), enumerable = has(flags, 'e'), writable = has(flags, 'w');
    if (entry.k === 'i') return { configurable, enumerable, writable, value: ctor };
    if (entry.k === 'v') return { configurable, enumerable, writable, value: entry.v.t === 'ref' || entry.v.t === 'o' ? undefined : decode(entry.v) };
    if (entry.k === 'm') return { configurable, enumerable, writable, value: target === ctor ? makeStatic(iface, entry) : makeMethod(iface, entry) };
    return { configurable, enumerable, get: entry.g ? (target === ctor ? makeStaticGetter(iface, entry) : makeGetter(iface, entry)) : undefined, set: entry.s ? makeSetter(iface, entry) : undefined };
  };
  const installEntry = (target, iface, entry, ctor) => {
    if (installable(entry)) define(target, keyOf(entry.n), entryDescriptor(target, iface, entry, ctor));
  };
  const templateEntries = Object.create(null);
  const templateProperty = (iface, index) => {
    const descriptor = entryDescriptor(protos[iface], iface, templateEntries[iface][index], ctors[iface]);
    return ['get' in descriptor, descriptor.value, descriptor.get, descriptor.set, Boolean(descriptor.writable), descriptor.enumerable, descriptor.configurable];
  };
  host.setTemplateResolver(templateProperty);
  let quietCreate = 0;
  const create = (iface, values) => {
    const info = infos[iface];
    const proto = protos[iface] || Object.prototype;
    const object = Object.create(proto);
    const brand = { iface: info ? info.cn : iface, values: values || shape.defaults[iface] || {}, over: Object.create(null), cache: new Map(), children: null, parent: null, attrs: null, listeners: null, realm: api };
    if (host.resolveInterface && !quietCreate) host.resolveInterface(brand.iface);
    if (brand.iface === 'Storage') return ctx.storageProxy(object, brand);
    brands.set(object, brand);
    let own = shape.own[iface];
    for (let current = parentOf[iface]; !own && current && !ES.has(current); current = parentOf[current]) own = shape.own[current];
    if (own) for (const entry of own) installEntry(object, brand.iface, entry, null);
    return object;
  };
  const construct = (info, args) => {
    const implementation = constructors[info.n];
    if (implementation) return implementation(args);
    const behavior = info.construct || 'TypeError: Illegal constructor.';
    if (isA(info.n, 'Event') && /At least 1 argument required/.test(behavior)) {
      if (args.length < 1) return throwCaptured(behavior);
      return ctx.eventInit(create(info.n), args[0], args[1]);
    }
    if (behavior.startsWith('ok')) return create(info.n);
    const required = /At least (\d+) arguments? required/.exec(behavior);
    if (required && args.length >= Number(required[1])) return create(info.n);
    return throwCaptured(behavior);
  };
  const makeConstructor = (info, proto) => {
    const behavior = info.call || 'TypeError: Illegal constructor.';
    const ctor = function () {
      if (new.target === undefined) {
        if (behavior === 'ok') return construct(info, Array.prototype.slice.call(arguments));
        return throwCaptured(behavior);
      }
      return construct(info, Array.prototype.slice.call(arguments));
    };
    define(ctor, 'prototype', { value: proto, writable: Boolean(info.pw), enumerable: false, configurable: false });
    nativeFunction(info.cn, ctor);
    setLength(ctor, info.l || 0);
    return ctor;
  };
  for (const info of shape.interfaces) {
    infos[info.n] = info;
    if (info.cn !== info.n) continue;
    parentOf[info.n] = info.pp && info.pp !== 'Object' && infos[info.pp] ? info.pp : (info.p || null);
    if (ES.has(info.n) && typeof g[info.n] === 'function') {
      ctors[info.n] = g[info.n];
      protos[info.n] = g[info.n].prototype;
      continue;
    }
    templateEntries[info.cn] = info.pr.filter(installable);
    const proto = host.templatedObject(info.cn, templateEntries[info.cn].map(entry => entry.n), info.pp && protos[info.pp] ? protos[info.pp] : Object.prototype);
    const ctor = makeConstructor(info, proto);
    if (info.p && ctors[info.p]) Object.setPrototypeOf(ctor, ctors[info.p]);
    for (const entry of info.st) installEntry(ctor, info.cn, entry, ctor);
    ctors[info.n] = ctor;
    protos[info.n] = proto;
  }
  for (const info of shape.interfaces) {
    if (info.cn !== info.n) {
      ctors[info.n] = ctors[info.cn];
      protos[info.n] = protos[info.cn];
    }
  }
  host.interfaceParents(parentOf);
  const realmShape = shape[realmName];
  const windowValues = Object.assign({}, realmShape.windowValues);
  const profileWindow = profile.window || {};
  const windowBrand = { iface: 'Window', values: windowValues, over: Object.create(null), cache: new Map(), children: null, parent: null, attrs: null, listeners: null, realm: null };
  for (const [name, value] of Object.entries(profileWindow)) windowBrand.over[name] = value;
  brands.set(g, windowBrand);
  const windowProperties = Object.create(protos.EventTarget);
  const windowPropertiesLevel = realmShape.chain.find(level => level.name === 'WindowProperties');
  if (windowPropertiesLevel) for (const entry of windowPropertiesLevel.own) installEntry(windowProperties, 'WindowProperties', entry, null);
  Object.setPrototypeOf(protos.Window, windowProperties);
  Object.setPrototypeOf(g, protos.Window);
  const existing = Object.create(null);
  for (const key of Reflect.ownKeys(g)) existing[typeof key === 'symbol' ? '@@' + key.description.replace(/^Symbol\./, '') : key] = Object.getOwnPropertyDescriptor(g, key);
  const keep = Object.create(null);
  const pageGlobals = profile.globals || {};
  for (const entry of realmShape.global) {
    const name = entry.n;
    if (/^\d+$/.test(name) || name === 'undefined' || name === 'NaN' || name === 'Infinity') continue;
    const key = keyOf(name);
    if (key === undefined) continue;
    const flags = entry.f || '';
    const previous = existing[name];
    keep[name] = true;
    if (previous && !previous.configurable) continue;
    if (previous) delete g[key];
    if (entry.k === 'i') {
      const value = ctors[name] || (previous && previous.value);
      if (value !== undefined) define(g, key, { configurable: has(flags, 'c'), enumerable: has(flags, 'e'), writable: has(flags, 'w'), value });
      continue;
    }
    if (entry.k === 'm') {
      let value = previous && 'value' in previous ? previous.value : undefined;
      if (value === undefined) value = hostGlobals[name] ? nativeFunction(entry.fn || name, hostGlobals[name]) : makeMethod('Window', entry);
      define(g, key, { configurable: has(flags, 'c'), enumerable: has(flags, 'e'), writable: has(flags, 'w'), value });
      continue;
    }
    if (entry.k === 'a') {
      define(g, key, { configurable: has(flags, 'c'), enumerable: has(flags, 'e'), get: entry.g ? makeGetter('Window', entry) : undefined, set: entry.s ? makeSetter('Window', entry) : undefined });
      continue;
    }
    if (entry.k === 'v') {
      let value = previous && 'value' in previous ? previous.value : undefined;
      if (Object.prototype.hasOwnProperty.call(pageGlobals, name)) value = Array.isArray(pageGlobals[name]) ? Array.from(pageGlobals[name]) : pageGlobals[name];
      else if (value === undefined && name !== 'undefined') {
        const namespace = shape.namespaces[name];
        value = namespace ? namespaceObject(name, namespace) : entry.v.t === 'o' ? plainObject(entry.v.c) : entry.v.t === 'ref' ? undefined : decode(entry.v);
      }
      define(g, key, { configurable: has(flags, 'c'), enumerable: has(flags, 'e'), writable: has(flags, 'w'), value });
    }
  }
  for (const name of Object.keys(existing)) {
    if (keep[name] || name.startsWith('__waa') || !existing[name].configurable) continue;
    delete g[keyOf(name)];
  }
  function namespaceObject(name, namespace) {
    const object = {};
    for (const entry of namespace.own) {
      if (entry.n === '@@toStringTag') { define(object, Symbol.toStringTag, { configurable: true, value: entry.v.v }); continue; }
      if (entry.k === 'm') {
        const method = ({ [entry.n](...args) { const implementation = methods[name + '.' + entry.n]; if (implementation) return implementation.call(this, null, args); return undefined; } })[entry.n];
        nativeFunction(entry.fn || entry.n, method);
        setLength(method, entry.l || 0);
        define(object, entry.n, { configurable: has(entry.f, 'c'), enumerable: has(entry.f, 'e'), writable: has(entry.f, 'w'), value: method });
      } else if (entry.k === 'v') {
        define(object, entry.n, { configurable: has(entry.f, 'c'), enumerable: has(entry.f, 'e'), writable: has(entry.f, 'w'), value: entry.v.t === 'o' ? plainObject(entry.v.c) : decode(entry.v) });
      }
    }
    return object;
  }
  const api = {
    realm: realmName,
    create,
    brandOf: object => brands.get(object),
    singleton(path) {
      if (path === 'window') return g;
      if (singletons[path] !== undefined) return singletons[path];
      const spec = (realmName === 'top' && shape.topSingletons[path]) || shape.singletons[path];
      if (!spec) return undefined;
      const values = Object.assign({}, spec.values);
      const object = create(spec.iface, values);
      if (spec.iface === 'Storage') brands.get(object).area = path;
      const overrides = (profile.values || {})[path];
      if (overrides) { const brand = brands.get(object); for (const [name, value] of Object.entries(overrides)) brand.over[name] = value; }
      if (path === 'location' && profile.location) Object.assign(brands.get(object).over, profile.location);
      if (path === 'document' && profile.location) Object.assign(brands.get(object).over, { URL: profile.location.href, documentURI: profile.location.href });
      singletons[path] = object;
      if (path === 'document') {
        quietCreate++;
        const doctype = create('DocumentType', { nodeType: { t: 'n', v: 10 }, nodeName: { t: 's', v: 'html' }, nodeValue: { t: 'null' }, textContent: { t: 'null' }, name: { t: 's', v: 'html' }, publicId: { t: 's', v: '' }, systemId: { t: 's', v: '' } });
        const root = ctx.elementFor(object, 'html');
        const head = ctx.elementFor(object, 'head');
        const body = ctx.elementFor(object, 'body');
        quietCreate--;
        brands.get(doctype).document = object;
        brands.get(object).over.doctype = doctype;
        singletons['document.documentElement'] = root;
        singletons['document.head'] = head;
        singletons['document.body'] = body;
        ctx.insert(object, doctype, null);
        ctx.insert(object, root, null);
        ctx.insert(root, head, null);
        ctx.insert(root, body, null);
      }
      return object;
    },
    stableSingleton: path => !path.startsWith('document.') || singletons.document !== undefined,
    ctor: name => ctors[name],
    proto: name => protos[name],
    pageOrigin: () => ctx.pageOrigin(),
    reportException: error => ctx.reportException(error),
    reportRejection: (type, promise, reason) => ctx.reportRejection(type, promise, reason),
    idleDeadline: (didTimeout, remaining) => {
      const deadline = create('IdleDeadline');
      ctx.brandFor(deadline).over.didTimeout = didTimeout;
      ctx.brandFor(deadline).remaining = remaining;
      return deadline;
    },
  };
  windowBrand.realm = api;
  const ctx = {
    shape, profile, host, g,
    Object, Function, Array, Boolean, Date, Number, String, RegExp, Error, TypeError, RangeError,
    BigInt, Map, Set, WeakMap, Promise, Symbol, Reflect, HostProxy, JSON, Math,
    Uint8Array, Uint8ClampedArray, Int8Array, ArrayBuffer, DataView, parseInt,
    reflectHas, reflectGet, reflectDescriptor, reflectDefine, reflectDelete, reflectOwnKeys, reflectPrototype,
    iteratorPrototype, native, nativeFunction, getters, setters, methods, constructors,
    brands, realmName, topRealm, ES, infos, protos, ctors, parentOf, singletons,
    pending, define, keyOf, has, setLength, throwCaptured, isA, brandCheck, brandError, brandOf,
    decode, plainObject, defaultFor, coerceLike, readValue, create, api,
    finalize() {
      memberTables = { getters: memberTable(getters), methods: memberTable(methods), special: Object.create(null) };
      for (const key of Object.keys(getters)) memberTables.special[key.slice(key.indexOf('.') + 1)] = true;
    },
  };
  for (const part of parts) part(ctx);
  host.onInstalled && host.onInstalled(api);
  return api;
})
