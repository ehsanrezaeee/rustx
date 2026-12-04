// Transparent platform input and accessibility projection. Rust supplies every
// visible rectangle, string, state and default action; DOM measurement is unused.
export function droppedFileMetadata(files) {
  const list = Array.from(files || []),
    bytes = (value) => new TextEncoder().encode(value).length;
  if (!list.length || list.length > 16) throw new Error('Invalid dropped-file count');
  return list.map((file) => {
    const name = file.name,
      mime = file.type || null,
      size = file.size;
    if (
      typeof name !== 'string' ||
      !name ||
      bytes(name) > 1024 ||
      ['.', '..'].includes(name) ||
      /[/\\\x00-\x1f\x7f-\x9f]/.test(name) ||
      (mime !== null &&
        (typeof mime !== 'string' || mime.length > 256 || /[^\x20-\x7e]/.test(mime))) ||
      !Number.isSafeInteger(size) ||
      size < 0
    )
      throw new Error('Invalid dropped-file metadata');
    return { name, mime, size };
  });
}
export class SemanticProjection {
  constructor(root, app, schedule, pump) {
    Object.assign(this, { root, app, schedule, pump });
    this.elements = new Map();
    this.listeners = new WeakMap();
    this.disposed = false;
    this.composing = new Set();
    this.dragPointer = null;
    this.suppressedClicks = new WeakSet();
    this.onSelection = () => {
      const el = document.activeElement;
      if (root.contains(el) && this.editable(el)) this.selection(el);
    };
    document.addEventListener('selectionchange', this.onSelection);
  }
  editable(el) {
    return el?.tagName === 'INPUT' || el?.tagName === 'TEXTAREA';
  }
  drop(el, native) {
    native.preventDefault();
    native.stopPropagation();
    let extra;
    try {
      extra = {
        files: droppedFileMetadata(native.dataTransfer?.files),
        x: native.clientX,
        y: native.clientY,
      };
    } catch {
      const data = {
        resource_error: { source: 'service', code: 'invalid_drop_metadata', status: null },
      };
      if (el) this.event(el, 'resource_error', data, native);
      else this.hostEvent('resource_error', data, native);
      return;
    }
    if (el) this.event(el, 'file_drop', extra, native);
    else this.hostEvent('file_drop', extra, native);
  }
  hostEvent(kind, extra = {}, native) {
    if (!this.app.host_event) return false;
    const result = JSON.parse(this.app.host_event(JSON.stringify({ kind, ...extra })));
    if (result.default_prevented && native?.cancelable) native.preventDefault();
    this.pump();
    this.schedule();
    return !!result.default_prevented;
  }
  cancelDrag() {
    if (this.dragPointer) {
      const { id, el } = this.dragPointer;
      this.event(el, 'pointer_cancel', { pointer_id: id, pointer_type: 'mouse' });
    }
  }
  event(el, kind, extra = {}, native) {
    if (!this.app.dispatch) return false;
    const result = JSON.parse(
      this.app.dispatch(Number(el.dataset.node), JSON.stringify({ kind, ...extra })),
    );
    if (result.default_prevented && native?.cancelable) native.preventDefault();
    const pointer = native?.pointerId ?? extra.pointer_id;
    if (result.pointer_capture && native?.pointerId !== undefined) {
      const capture = this.elements.get(result.pointer_capture) || el;
      if (result.drag_capture) this.dragPointer = { id: pointer, el: capture };
      try {
        capture.setPointerCapture(pointer);
      } catch (error) {
        if (!result.drag_capture) throw error;
        this.cancelDrag();
      }
    }
    const drag = this.dragPointer?.id === pointer ? this.dragPointer : null;
    if (result.suppress_click) this.suppressedClicks.add(drag?.el || el);
    if (result.pointer_released || result.suppress_click) {
      if (drag) this.dragPointer = null;
      const capture = drag?.el || el;
      if (pointer !== undefined && capture.hasPointerCapture(pointer))
        capture.releasePointerCapture(pointer);
    }
    if (
      result.handled &&
      result.default_prevented &&
      kind.startsWith('pointer_') &&
      this.editable(el)
    ) {
      if (kind === 'pointer_down') el.focus({ preventScroll: true });
      this.syncEditor(el);
    }
    this.pump();
    this.schedule();
    return !!result.default_prevented;
  }
  selection(el) {
    if (el.selectionStart === null || el.selectionStart === undefined) {
      this.app.edit_sync?.(
        Number(el.dataset.node),
        el.value,
        el.value.length,
        el.value.length,
        this.composing.has(el),
      );
      this.schedule();
      return;
    }
    const a = el.selectionDirection === 'backward' ? el.selectionEnd : el.selectionStart,
      b = el.selectionDirection === 'backward' ? el.selectionStart : el.selectionEnd;
    this.app.edit_sync?.(Number(el.dataset.node), el.value, a, b, this.composing.has(el));
    this.schedule();
  }
  syncEditor(el) {
    if (!this.editable(el) || this.composing.has(el) || !this.app.edit_selection) return;
    const id = Number(el.dataset.node),
      selection = JSON.parse(this.app.edit_selection(id)),
      value = this.app.edit_value?.(id);
    if (typeof value === 'string' && el.value !== value) el.value = value;
    if (selection && el.type !== 'email') {
      const [a, b] = selection;
      el.setSelectionRange(Math.min(a, b), Math.max(a, b), a > b ? 'backward' : 'forward');
    }
  }
  tag(n) {
    const c = n.control || {};
    if (n.role === 'textbox' || c.editable) return c.multiline ? 'textarea' : 'input';
    if (n.role === 'link') return 'a';
    return n.focusable ? 'button' : 'span';
  }
  create(n) {
    if (this.disposed) throw new Error('Semantic projection is disposed');
    const c = n.control || {},
      tag = this.tag(n);
    const el = document.createElement(tag);
    const controller = new AbortController();
    this.listeners.set(el, controller);
    const listen = (type, handler) =>
      el.addEventListener(type, handler, { signal: controller.signal });
    el.id = `rustx-${n.id}`;
    el.dataset.node = n.id;
    el.className = tag === 'span' ? 'text' : 'control';
    if (tag === 'button') el.type = 'button';
    listen('focus', () => {
      this.app.focus(n.id);
      this.schedule();
    });
    listen('blur', () => {
      this.app.blur?.(n.id);
      this.event(el, 'blur');
    });
    listen('dragover', (e) => e.preventDefault());
    listen('drop', (e) => this.drop(el, e));
    if (tag === 'input' || tag === 'textarea') {
      el.autocomplete = c.input_type === 'password' ? 'current-password' : 'off';
      el.spellcheck = false;
      listen('beforeinput', (e) =>
        this.event(
          el,
          'before_input',
          { value: e.data || '', input_type: e.inputType || '', composing: e.isComposing },
          e,
        ),
      );
      listen('input', (e) => {
        if (this.app.edit_sync) this.selection(el);
        else this.app.input(n.id, el.value, e.isComposing);
        this.pump();
        this.schedule();
      });
      listen('select', () => this.selection(el));
      listen('compositionstart', (e) => {
        this.composing.add(el);
        this.event(el, 'composition_start', { value: e.data || '' });
      });
      listen('compositionupdate', (e) =>
        this.event(el, 'composition_update', { value: e.data || '' }),
      );
      listen('compositionend', (e) => {
        this.composing.delete(el);
        this.selection(el);
        this.event(el, 'composition_end', { value: e.data || '' });
      });
      for (const kind of ['copy', 'cut', 'paste']) listen(kind, (e) => this.event(el, kind, {}, e));
    } else if (n.focusable) {
      listen('click', (e) => {
        if (e.detail !== 0 && this.suppressedClicks.delete(el)) {
          e.preventDefault();
          return;
        }
        if (tag === 'a') {
          this.event(
            el,
            'click',
            { ctrl: e.ctrlKey, meta: e.metaKey, shift: e.shiftKey, alt: e.altKey },
            e,
          );
          return;
        }
        this.app.activate(n.id);
        this.pump();
        this.schedule();
      });
    }
    listen('keydown', (e) => {
      // Browser/OS shortcuts keep their native behavior unless Rust handles them.
      const composing = e.isComposing || this.composing.has(el);
      const prevented = this.event(
        el,
        'key_down',
        {
          key: e.key,
          shift: e.shiftKey,
          ctrl: e.ctrlKey,
          alt: e.altKey,
          meta: e.metaKey,
          composing,
        },
        e,
      );
      let handled = false;
      if (!prevented && !composing && e.key !== 'Tab' && this.app.key_event)
        handled = this.app.key_event(n.id, e.key, e.shiftKey, e.ctrlKey, e.altKey, e.metaKey);
      if (handled) e.preventDefault();
      // A handled key changes Rust before the next visual frame. Update the
      // platform bridge now so queued selection events and subsequent native
      // typing cannot send its previous value/caret back over that edit.
      if (prevented || handled) this.syncEditor(el);
      this.schedule();
    });
    listen('keyup', (e) =>
      this.event(
        el,
        'key_up',
        { key: e.key, shift: e.shiftKey, ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey },
        e,
      ),
    );
    for (const [native, kind] of [
      ['pointerdown', 'pointer_down'],
      ['pointermove', 'pointer_move'],
      ['pointerup', 'pointer_up'],
      ['pointercancel', 'pointer_cancel'],
      ['pointerenter', 'pointer_enter'],
      ['pointerleave', 'pointer_leave'],
    ]) {
      listen(native, (e) => {
        if (kind === 'pointer_down') this.suppressedClicks.delete(el);
        this.event(
          el,
          kind,
          {
            pointer_id: e.pointerId,
            x: e.clientX,
            y: e.clientY,
            button: e.button,
            buttons: e.buttons,
            pointer_type: e.pointerType,
            shift: e.shiftKey,
            ctrl: e.ctrlKey,
            meta: e.metaKey,
            alt: e.altKey,
          },
          e,
        );
      });
    }
    listen('lostpointercapture', (event) => {
      if (this.dragPointer?.el === el && this.dragPointer.id === event.pointerId) this.cancelDrag();
    });
    if (n.role === 'img' && n.focusable) {
      let pointer;
      listen('pointerdown', (e) => {
        if (e.defaultPrevented) return;
        pointer = [e.clientX, e.clientY, false];
        el.setPointerCapture(e.pointerId);
        el.focus({ preventScroll: true });
        e.preventDefault();
      });
      listen('pointermove', (e) => {
        if (e.defaultPrevented) return;
        if (!pointer) return;
        const dx = e.clientX - pointer[0],
          dy = e.clientY - pointer[1];
        if (dx || dy) {
          this.app.canvas_pan(n.id, dx, dy);
          pointer = [e.clientX, e.clientY, true];
          this.schedule();
        }
      });
      listen('pointerup', (e) => {
        if (e.defaultPrevented) {
          pointer = null;
          return;
        }
        if (pointer && !pointer[2]) this.app.canvas_pick(n.id, e.clientX, e.clientY);
        pointer = null;
        this.schedule();
      });
      listen('pointercancel', () => {
        pointer = null;
      });
    }
    this.root.append(el);
    this.elements.set(n.id, el);
    return el;
  }
  remove(id, el) {
    if (this.dragPointer?.el === el) this.cancelDrag();
    this.listeners.get(el)?.abort();
    this.listeners.delete(el);
    this.composing.delete(el);
    el.remove();
    this.elements.delete(id);
  }
  sync(semantic, inspection) {
    if (this.disposed) return;
    const boxes = new Map(inspection.nodes.map((n) => [n.node, n])),
      seen = new Set(),
      ownership = new Map(),
      flat = [];
    const walk = (n, owner = null) => {
      if (n.control?.hidden) return;
      n.owner = owner;
      flat.push(n);
      for (const child of n.children || []) walk(child, n.role === 'group' ? owner : n.id);
    };
    walk(semantic);
    const byAppId = new Map();
    for (const n of flat) {
      if (n.app_id && !byAppId.has(n.app_id)) byAppId.set(n.app_id, n.id);
    }
    const relation = (value) =>
      value
        ?.split(/\s+/)
        .filter(Boolean)
        .map((id) => {
          const target = byAppId.get(id);
          return target === undefined ? id : `rustx-${target}`;
        })
        .join(' ');
    let modal;
    this.flat = flat;
    for (const n of flat) {
      if (n.role === 'group' && !n.label && !n.control?.modal && !n.draggable) continue;
      const g = boxes.get(n.id);
      if (!g) continue;
      seen.add(n.id);
      const c = n.control || {};
      let el = this.elements.get(n.id);
      if (el && el.localName !== this.tag(n)) {
        this.remove(n.id, el);
        el = null;
      }
      if (!el) el = this.create(n);
      el.dataset.testid = n.app_id || '';
      el.dataset.scrollNode = g.scroll_parent || '';
      if (n.owner) {
        const owned = ownership.get(n.owner) || [];
        owned.push(el.id);
        ownership.set(n.owner, owned);
      }
      const attr = (key, value) => {
        if (value === null || value === undefined || value === '') el.removeAttribute(key);
        else el.setAttribute(key, String(value));
      };
      attr('role', n.role === 'text' ? null : n.role);
      attr('aria-label', n.label || null);
      attr('aria-disabled', c.disabled || null);
      attr('aria-readonly', c.read_only || null);
      for (const key of ['checked', 'selected', 'expanded', 'modal']) attr(`aria-${key}`, c[key]);
      attr('aria-describedby', relation(c.described_by));
      attr('aria-labelledby', relation(c.labelled_by));
      attr('aria-controls', relation(c.controls));
      attr('aria-valuemin', c.min);
      attr('aria-valuemax', c.max);
      attr('aria-valuenow', n.role === 'slider' || n.role === 'progressbar' ? n.value : null);
      attr('aria-valuetext', c.value_text || (n.role === 'combobox' ? n.value : null));
      attr('aria-level', c.level);
      attr('aria-sort', c.sort);
      attr('aria-multiline', c.multiline || null);
      attr('aria-invalid', c.invalid || null);
      attr('aria-required', c.required || null);
      attr('aria-live', c.live);
      attr('aria-rowcount', c.row_count);
      attr('aria-rowindex', n.role === 'row' ? n.position?.[0] : null);
      attr('aria-posinset', n.role === 'row' ? null : n.position?.[0]);
      attr('aria-setsize', n.role === 'row' ? null : n.position?.[1]);
      el.tabIndex = c.disabled ? -1 : (c.tab_index ?? (n.focusable ? 0 : -1));
      if ('disabled' in el) el.disabled = !!c.disabled;
      el.lang = c.lang || '';
      el.dir = c.direction || 'auto';
      if (el.tagName === 'A') el.href = c.href || '#';
      if (this.editable(el)) {
        if (el.tagName === 'INPUT')
          el.type =
            c.input_type === 'password' ? 'password' : c.input_type === 'email' ? 'email' : 'text';
        el.readOnly = !!c.read_only;
        el.required = !!c.required;
        if (g.editing && el.scrollTop !== g.editing.scroll_y) el.scrollTop = g.editing.scroll_y;
        const value = c.input_type === 'password' ? this.app.edit_value?.(n.id) || '' : n.value;
        if (!this.composing.has(el) && el.value !== value) {
          const a = el.selectionStart,
            b = el.selectionEnd;
          el.value = value;
          if (document.activeElement === el && a !== null && el.type !== 'email')
            el.setSelectionRange(Math.min(a, value.length), Math.min(b, value.length));
        }
        if (
          !this.composing.has(el) &&
          document.activeElement === el &&
          g.editing &&
          el.type !== 'email'
        ) {
          const { anchor_utf16: a, focus_utf16: b } = g.editing;
          if (el.selectionStart !== Math.min(a, b) || el.selectionEnd !== Math.max(a, b))
            el.setSelectionRange(Math.min(a, b), Math.max(a, b), a > b ? 'backward' : 'forward');
        }
      } else if (el.textContent !== n.label) el.textContent = n.label;
      const [x, y, w, h] = g.rect,
        [vx, vy, vw, vh] = g.visible_rect;
      Object.assign(el.style, {
        position: 'absolute',
        left: `${x}px`,
        top: `${y}px`,
        width: `${Math.max(1, w)}px`,
        height: `${Math.max(1, h)}px`,
        zIndex: String(g.paint_order ?? 0),
        pointerEvents:
          n.focusable ||
          n.draggable ||
          c.row_count !== undefined ||
          ['list', 'dialog'].includes(n.role)
            ? 'auto'
            : 'none',
        clipPath:
          vw > 0 && vh > 0
            ? `inset(${Math.max(0, vy - y)}px ${Math.max(0, x + w - vx - vw)}px ${Math.max(0, y + h - vy - vh)}px ${Math.max(0, vx - x)}px)`
            : 'inset(100%)',
      });
      if (c.modal) modal = el;
    }
    for (const [id, el] of this.elements) {
      if (!seen.has(id)) {
        this.remove(id, el);
      } else {
        const owned = ownership.get(id);
        if (owned?.length) el.setAttribute('aria-owns', owned.join(' '));
        else el.removeAttribute('aria-owns');
      }
    }
    const order = inspection.nodes.map((n) => this.elements.get(n.node)).filter(Boolean),
      active = order.indexOf(document.activeElement),
      old = [...this.root.children].indexOf(document.activeElement);
    const arrange = (items, anchor) => {
      for (let i = items.length - 1; i >= 0; i--) {
        if (items[i].nextElementSibling !== anchor) this.root.insertBefore(items[i], anchor);
        anchor = items[i];
      }
    };
    if (active >= 0) {
      arrange(order.slice(0, active), order[active]);
      arrange(order.slice(active + 1), null);
    } else arrange(order, null);
    if (active >= 0 && active !== old) {
      this.app.focus(Number(document.activeElement.dataset.node));
      this.schedule();
    }
    this.modal = modal;
    this.flat = flat;
    const allowed = new Set();
    if (modal) {
      const walk = (n) => {
        allowed.add(String(n.id));
        for (const child of n.children || []) walk(child);
      };
      const tree = flat.find((n) => `rustx-${n.id}` === modal.id);
      if (tree) walk(tree);
    }
    for (const el of this.elements.values()) el.inert = !!modal && !allowed.has(el.dataset.node);
    // Rust owns dialog focus and restores the correct opener when a layer closes.
    const focused = inspection.focused && this.elements.get(inspection.focused);
    if (focused && focused !== document.activeElement && !focused.inert)
      focused.focus({ preventScroll: true });
  }
  controls(modal = this.modal) {
    let allowed;
    if (modal) {
      allowed = new Set();
      const start = this.flat?.find((n) => `rustx-${n.id}` === modal.id);
      const walk = (n) => {
        allowed.add(String(n.id));
        for (const child of n.children || []) walk(child);
      };
      if (start) walk(start);
    }
    return [...this.root.children].filter(
      (el) => el.tabIndex >= 0 && !el.disabled && (!allowed || allowed.has(el.dataset.node)),
    );
  }
  tab(e) {
    if (e.defaultPrevented || e.key !== 'Tab' || e.altKey || e.ctrlKey || e.metaKey) return;
    if (document.activeElement !== document.body && !this.root.contains(document.activeElement))
      return;
    const list = this.controls(),
      i = list.indexOf(document.activeElement);
    let next = i < 0 ? (e.shiftKey ? list.length - 1 : 0) : i + (e.shiftKey ? -1 : 1);
    if (this.modal && list.length) next = (next + list.length) % list.length;
    if (next >= 0 && next < list.length) {
      e.preventDefault();
      list[next].focus({ preventScroll: true });
    }
  }
  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    document.removeEventListener('selectionchange', this.onSelection);
    for (const [id, el] of this.elements) this.remove(id, el);
    this.flat = [];
    this.modal = null;
  }
}
