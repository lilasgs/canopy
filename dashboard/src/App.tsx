import { useState, useEffect } from 'react';
import { Routes, Route, Navigate } from 'react-router-dom';
import DashboardLayout from './layouts/DashboardLayout';
import DashboardPage from './pages/DashboardPage';
import AppsPage from './pages/AppsPage';
import AppDetailPage from './pages/AppDetailPage';
import ReleaseDetailPage from './pages/ReleaseDetailPage';
import FlagsPage from './pages/FlagsPage';
import RolloutsPage from './pages/RolloutsPage';
import SettingsPage from './pages/SettingsPage';
import DevicesPage from './pages/DevicesPage';
import SetupPage from './pages/SetupPage';
import { setOnAuthError } from './api/client';

function isAuthenticated(): boolean {
  return !!localStorage.getItem('canopy_token');
}

export default function App() {
  const [authenticated, setAuthenticated] = useState(isAuthenticated());

  useEffect(() => {
    setOnAuthError(() => setAuthenticated(false));
  }, []);

  if (!authenticated) {
    return <SetupPage onComplete={() => setAuthenticated(true)} />;
  }

  return (
    <Routes>
      <Route element={<DashboardLayout />}>
        <Route path="/" element={<Navigate to="/dashboard" replace />} />
        <Route path="/dashboard" element={<DashboardPage />} />
        <Route path="/apps" element={<AppsPage />} />
        <Route path="/apps/:id" element={<AppDetailPage />} />
        <Route path="/releases/:id" element={<ReleaseDetailPage />} />
        <Route path="/devices" element={<DevicesPage />} />
        <Route path="/rollouts" element={<RolloutsPage />} />
        <Route path="/flags" element={<FlagsPage />} />
        <Route path="/settings" element={<SettingsPage />} />
        <Route path="*" element={<Navigate to="/dashboard" replace />} />
      </Route>
    </Routes>
  );
}
