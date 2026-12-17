// Panel: la entrada. Pide la contraseña y, si falta configurar algo, dice qué.
import { useState } from 'react';
import { ArrowRight, TriangleExclamation } from '@gravity-ui/icons';
import { Button, Card, FieldError, Form, Input, Label, Spinner, TextField } from '@heroui/react';
import { usePanel } from './datos.jsx';

const Marco = ({ children }) => (
  <div className="pn-gate">
    <Card className="w-full max-w-sm gap-5 p-7">
      <img src="/favicon.svg" alt="" width="44" height="44" />
      {children}
    </Card>
  </div>
);

export function Entrada() {
  const { phase, why, login, retry } = usePanel();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  if (phase === 'loading') {
    return (
      <div className="pn-gate">
        <Spinner size="lg" aria-label="Cargando el panel" />
      </div>
    );
  }
  if (phase === 'setup') {
    return (
      <Marco>
        <div className="flex flex-col gap-2">
          <h1 className="text-xl font-semibold">Falta un paso</h1>
          <p className="text-sm text-muted">{why === 'clave' ? 'El panel todavía no tiene contraseña. Se define en Cloudflare:' : 'Falta enlazar el almacén de datos. Se crea solo en el próximo despliegue.'}</p>
        </div>
        {why === 'clave' && (
          <ol className="flex list-decimal flex-col gap-2 pl-5 text-sm">
            <li>Abre Workers y Pages, entra en «webschwarckdev» y busca Variables and Secrets en Settings.</li>
            <li>Añade el secreto <code>ADMIN_PASSWORD</code>, de 10 caracteres o más.</li>
            <li>Guarda y vuelve a cargar esta página.</li>
          </ol>
        )}
        <Button onPress={retry}>Volver a comprobar</Button>
      </Marco>
    );
  }
  if (phase === 'error') {
    return (
      <Marco>
        <div className="flex flex-col gap-2">
          <h1 className="flex items-center gap-2 text-xl font-semibold"><TriangleExclamation className="size-5 text-warning" />No se pudo cargar</h1>
          <p className="text-sm text-muted">{why}</p>
        </div>
        <Button onPress={retry}>Reintentar</Button>
      </Marco>
    );
  }
  return (
    <Marco>
      <div className="flex flex-col gap-1">
        <h1 className="text-xl font-semibold">Entrar al panel</h1>
        <p className="text-sm text-muted">Tus apps, el negocio en línea y el sitio web.</p>
      </div>
      <Form
        className="flex flex-col gap-4"
        onSubmit={async (e) => {
          e.preventDefault();
          const form = e.currentTarget;
          setBusy(true);
          setError('');
          try {
            await login(String(new FormData(form).get('password') || ''));
          } catch (err) {
            setError(err.message);
            form.reset();
          } finally {
            setBusy(false);
          }
        }}
      >
        <TextField name="password" type="password" isRequired autoFocus isInvalid={Boolean(error)} onChange={() => error && setError('')}>
          <Label>Contraseña</Label>
          <Input autoComplete="current-password" />
          <FieldError>{error}</FieldError>
        </TextField>
        <Button type="submit" isPending={busy} fullWidth>
          Entrar
          <ArrowRight />
        </Button>
      </Form>
    </Marco>
  );
}
