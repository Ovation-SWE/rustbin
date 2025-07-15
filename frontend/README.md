# Rust Pastebin Frontend

A modern, Catppuccin-themed web interface for the Rust Pastebin API.

## Features

- ✅ Create pastes with required title and content
- ✅ Optional management password for paste deletion
- ✅ Optional expiration time
- ✅ View pastes by ID
- ✅ Password-protected paste viewing
- ✅ Copy paste URL to clipboard
- ✅ Delete pastes with management password
- ✅ Beautiful Catppuccin Mocha theme

## Usage

### Local Development

1. Make sure your backend API is running on `http://localhost:3000`
2. Open `index.html` in your web browser or use a local server:

```bash
# Using Python 3
python -m http.server 8080

# Using Node.js (npx)
npx http-server -p 8080

# Using PHP
php -S localhost:8080
```

3. Open `http://localhost:8080` in your browser

### Configuration

To change the API base URL, edit `script.js`:

```javascript
const API_BASE_URL = 'http://localhost:3000'; // Change this to match your backend
```

## API Endpoints Used

- `POST /pastes` - Create a new paste
- `GET /pastes/{id}` - Retrieve a paste by ID
- `DELETE /pastes/{id}` - Delete a paste (requires management password)

## Theme

The UI uses the Catppuccin Mocha color scheme with:
- Dark background (Base: #1e1e2e)
- Accent colors: Blue, Mauve, Green, Red
- Smooth transitions and modern design
- Responsive layout for mobile devices
