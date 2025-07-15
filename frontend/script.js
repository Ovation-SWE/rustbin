// API base URL - adjust if your backend runs on a different port
const API_BASE_URL = 'http://localhost:3000';

// Get current paste ID from URL hash if present
let currentPasteId = null;
let currentReadPassword = null;

// Initialize on page load
document.addEventListener('DOMContentLoaded', () => {
    // Check if URL hash contains a paste ID
    if (window.location.hash) {
        const pasteId = window.location.hash.substring(1);
        if (pasteId) {
            document.getElementById('paste-id-input').value = pasteId;
            showViewSection();
            loadPaste();
        }
    }

    // Handle form submission
    const form = document.getElementById('paste-form');
    form.addEventListener('submit', handleCreatePaste);
});

async function handleCreatePaste(e) {
    e.preventDefault();

    const title = document.getElementById('title').value.trim();
    const content = document.getElementById('content').value.trim();
    const managementPassword = document.getElementById('management-password').value.trim() || null;
    const expiresAfter = document.getElementById('expires-after').value 
        ? parseInt(document.getElementById('expires-after').value) 
        : null;

    // Validate required fields
    if (!title || !content) {
        showError('Title and content are required');
        return;
    }

    try {
        const response = await fetch(`${API_BASE_URL}/pastes`, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
            },
            body: JSON.stringify({
                title: title || null,
                content,
                management_password: managementPassword,
                expires_after_mins: expiresAfter,
            }),
        });

        if (!response.ok) {
            const error = await response.text();
            throw new Error(error || `HTTP ${response.status}: ${response.statusText}`);
        }

        const data = await response.json();
        showSuccessResult(data.id);
    } catch (error) {
        showError(`Failed to create paste: ${error.message}`);
    }
}

function showSuccessResult(pasteId) {
    document.getElementById('create-section').classList.add('hidden');
    document.getElementById('result-section').classList.remove('hidden');
    document.getElementById('view-section').classList.add('hidden');

    const pasteUrl = `${window.location.origin}${window.location.pathname}#${pasteId}`;
    document.getElementById('paste-url').value = pasteUrl;
    document.getElementById('paste-id').textContent = pasteId;
    currentPasteId = pasteId;
}

async function viewPaste() {
    const pasteId = document.getElementById('paste-id').textContent;
    document.getElementById('paste-id-input').value = pasteId;
    showViewSection();
    await loadPaste();
}

function showViewSection() {
    document.getElementById('create-section').classList.add('hidden');
    document.getElementById('result-section').classList.add('hidden');
    document.getElementById('view-section').classList.remove('hidden');
}

async function loadPaste() {
    const pasteId = document.getElementById('paste-id-input').value.trim();
    
    if (!pasteId) {
        showError('Please enter a paste ID');
        return;
    }

    currentPasteId = pasteId;
    currentReadPassword = null;

    await fetchPaste(pasteId);
}

async function loadPasteWithPassword() {
    const password = document.getElementById('read-password').value.trim();
    
    if (!currentPasteId) {
        showError('No paste ID available');
        return;
    }

    currentReadPassword = password;
    await fetchPaste(currentPasteId, password);
}

async function fetchPaste(pasteId, readPassword = null) {
    // Hide previous results
    document.getElementById('paste-display').classList.add('hidden');
    document.getElementById('password-prompt').classList.add('hidden');
    document.getElementById('error-message').classList.add('hidden');

    try {
        const headers = {};
        if (readPassword) {
            headers['X-Paste-Read-Password'] = readPassword;
        }

        const response = await fetch(`${API_BASE_URL}/pastes/${pasteId}`, {
            method: 'GET',
            headers,
        });

        if (response.status === 403) {
            // Password required
            document.getElementById('password-prompt').classList.remove('hidden');
            showError('This paste is password protected. Please enter the read password.');
            return;
        }

        if (response.status === 404) {
            showError('Paste not found');
            return;
        }

        if (!response.ok) {
            const error = await response.text();
            throw new Error(error || `HTTP ${response.status}: ${response.statusText}`);
        }

        const data = await response.json();
        displayPaste(data);
    } catch (error) {
        showError(`Failed to load paste: ${error.message}`);
    }
}

function displayPaste(paste) {
    document.getElementById('password-prompt').classList.add('hidden');
    document.getElementById('error-message').classList.add('hidden');
    
    // Display paste content
    document.getElementById('display-title').textContent = paste.title || 'Untitled';
    document.getElementById('display-id').textContent = `ID: ${paste.id}`;
    
    if (paste.created_at) {
        const date = new Date(paste.created_at);
        document.getElementById('display-created').textContent = `Created: ${date.toLocaleString()}`;
    } else {
        document.getElementById('display-created').textContent = '';
    }
    
    document.getElementById('display-content').textContent = paste.content;
    
    // Show delete button if management password is available
    // For now, we'll show it - you can enhance this to check if password exists
    const deleteBtn = document.getElementById('delete-btn');
    deleteBtn.style.display = 'inline-block';
    deleteBtn.onclick = () => deletePaste();
    
    document.getElementById('paste-display').classList.remove('hidden');
    
    // Update URL hash
    window.location.hash = paste.id;
}

async function deletePaste() {
    if (!currentPasteId) {
        showError('No paste selected');
        return;
    }

    const password = prompt('Enter management password to delete this paste:');
    if (!password) {
        return;
    }

    try {
        const response = await fetch(`${API_BASE_URL}/pastes/${currentPasteId}`, {
            method: 'DELETE',
            headers: {
                'X-Paste-Management-Password': password,
            },
        });

        if (response.status === 401) {
            showError('Incorrect management password');
            return;
        }

        if (response.status === 404) {
            showError('Paste not found');
            return;
        }

        if (!response.ok) {
            const error = await response.text();
            throw new Error(error || `HTTP ${response.status}: ${response.statusText}`);
        }

        alert('Paste deleted successfully');
        createNew();
    } catch (error) {
        showError(`Failed to delete paste: ${error.message}`);
    }
}

function copyToClipboard() {
    const urlInput = document.getElementById('paste-url');
    urlInput.select();
    urlInput.setSelectionRange(0, 99999); // For mobile devices
    
    navigator.clipboard.writeText(urlInput.value).then(() => {
        const btn = event.target;
        const originalText = btn.textContent;
        btn.textContent = 'Copied!';
        btn.style.background = 'var(--green)';
        setTimeout(() => {
            btn.textContent = originalText;
            btn.style.background = '';
        }, 2000);
    }).catch(err => {
        showError('Failed to copy to clipboard');
    });
}

function createNew() {
    document.getElementById('create-section').classList.remove('hidden');
    document.getElementById('result-section').classList.add('hidden');
    document.getElementById('view-section').classList.add('hidden');
    
    // Reset form
    document.getElementById('paste-form').reset();
    
    // Clear URL hash
    window.location.hash = '';
    
    // Scroll to top
    window.scrollTo(0, 0);
}

function showError(message) {
    const errorDiv = document.getElementById('error-message');
    errorDiv.textContent = message;
    errorDiv.classList.remove('hidden');
    
    // Scroll to error
    errorDiv.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
}
