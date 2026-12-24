const MeshUI = (() => {
  function readPreference(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }

  function savePreference(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // A blocked storage API should only disable persistence.
    }
  }

  async function copyCode(source) {
    const english = document.documentElement.lang === 'en';
    let feedback = source.parentElement.querySelector('[data-copy-feedback]');
    if (!feedback) {
      feedback = document.createElement('p');
      feedback.dataset.copyFeedback = '';
      feedback.className = 'row-meta';
      feedback.setAttribute('role', 'status');
      source.after(feedback);
    }
    try {
      await navigator.clipboard.writeText(source.textContent);
      feedback.textContent = english ? 'Copied' : 'Đã sao chép';
    } catch {
      window.getSelection()?.selectAllChildren(source);
      feedback.textContent = english
        ? 'Use the Copy command on the selected text.'
        : 'Hãy dùng lệnh Sao chép trên phần chữ đã chọn.';
    }
  }

  function updateNavigation(field, target) {
    const attr = field === 'devView' ? 'data-dev-view' : 'data-view';
    for (const button of document.querySelectorAll('[' + attr + ']')) {
      const current = button.dataset[field] === target;
      button.classList.toggle('active', current);
      if (current) button.setAttribute('aria-current', 'page');
      else button.removeAttribute('aria-current');
    }
  }

  function tabs(group, onChange) {
    const buttons = Array.from(group.querySelectorAll('[role="tab"]'));
    const panels = buttons.map((button) => document.getElementById(button.getAttribute('aria-controls')));

    function select(index) {
      buttons.forEach((button, i) => {
        button.classList.toggle('is-active', i === index);
        button.setAttribute('aria-selected', String(i === index));
        button.tabIndex = i === index ? 0 : -1;
        panels[i].hidden = i !== index;
      });
    }

    buttons.forEach((button, i) => {
      if (!button.id) button.id = panels[i].id + '-tab';
      panels[i].setAttribute('aria-labelledby', button.id);
      button.addEventListener('click', () => {
        select(i);
        onChange(button);
      });
      button.addEventListener('keydown', (event) => {
        const last = buttons.length - 1;
        const destinations = {
          Home: 0,
          End: last,
          ArrowLeft: i === 0 ? last : i - 1,
          ArrowRight: i === last ? 0 : i + 1,
        };
        if (!Object.hasOwn(destinations, event.key)) return;
        event.preventDefault();
        const next = buttons[destinations[event.key]];
        next.focus();
        next.click();
      });
    });
    select(0);
    return { select };
  }

  return { readPreference, savePreference, copyCode, updateNavigation, tabs };
})();
