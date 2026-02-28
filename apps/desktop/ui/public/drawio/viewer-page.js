// ScreensModule.md SM-DG-5, SM-DG-6: the viewer page's side of the hand-off. It accepts a message
// only from its parent, draws the diagram's chosen page with the viewer's zoom toolbar only, and
// answers "ordin-diagram-drawn" or "ordin-diagram-failed". Links in the diagram do not navigate.
// SPEC-GAP-1: SM-DG-1 names three files; the page's policy allows no inline script, so this
// handler is a fourth file served from the app's origin beside the two viewer scripts.
// spec: ordin-desktop/components/ScreensModule#SM-DG-5
// spec: ordin-desktop/components/ScreensModule#SM-DG-6
(function () {
  'use strict';

  function answer(type) {
    window.parent.postMessage({ type: type }, '*');
  }

  // Links never navigate the frame (SM-DG-6).
  document.addEventListener(
    'click',
    function (event) {
      var target = event.target;
      while (target && target !== document) {
        if (target.tagName === 'A') {
          event.preventDefault();
          event.stopPropagation();
          return;
        }
        target = target.parentNode;
      }
    },
    true,
  );

  function draw(data) {
    var holder = document.getElementById('diagram');
    holder.innerHTML = '';
    var dark = data.theme === 'dark';
    document.body.className = dark ? 'dark' : '';
    var doc = mxUtils.parseXml(data.xml);
    var root = doc && doc.documentElement;
    if (!root || root.nodeName !== 'mxfile') {
      throw new Error('not an mxfile');
    }
    var container = document.createElement('div');
    holder.appendChild(container);
    var viewer = new GraphViewer(container, root, {
      page: typeof data.page === 'number' ? data.page : 0,
      toolbar: 'zoom',
      'toolbar-nohide': true,
      lightbox: false,
      nav: false,
      edit: null,
      highlight: 'none',
      resize: true,
      'auto-fit': true,
      'dark-mode': dark,
    });
    if (viewer && viewer.graph) {
      viewer.graph.setEnabled(false);
      viewer.graph.setTooltips(false);
    }
  }

  window.addEventListener('message', function (event) {
    if (event.source !== window.parent) return;
    var data = event.data;
    if (!data || data.type !== 'ordin-diagram' || typeof data.xml !== 'string') return;
    try {
      draw(data);
      answer('ordin-diagram-drawn');
    } catch (e) {
      answer('ordin-diagram-failed');
    }
  });
})();
