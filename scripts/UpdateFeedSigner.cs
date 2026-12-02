using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;

public static class UpdateFeedSigner
{
    public static void SignManifestFile(string manifestPath, string signaturePath, string pkcs8KeyBase64)
    {
        byte[] payload = File.ReadAllBytes(manifestPath);
        byte[] keyBytes = Convert.FromBase64String(pkcs8KeyBase64.Trim());
        using (ECDsa ecdsa = ECDsa.Create())
        {
            ecdsa.ImportPkcs8PrivateKey(keyBytes, out _);
            byte[] sig = ecdsa.SignData(payload, HashAlgorithmName.SHA256);
            if (sig.Length != 64)
            {
                throw new InvalidOperationException("Unexpected ECDSA P-256 signature length: " + sig.Length);
            }
            string tempPath = signaturePath + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllText(tempPath, Convert.ToBase64String(sig), new UTF8Encoding(false));
                if (File.Exists(signaturePath))
                {
                    File.Replace(tempPath, signaturePath, null);
                }
                else
                {
                    File.Move(tempPath, signaturePath);
                }
            }
            finally
            {
                if (File.Exists(tempPath)) File.Delete(tempPath);
            }
        }
    }
}
