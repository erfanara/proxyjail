
# General structure of project

In this document I'll explain about the project components. Proxyjail is consisted of these crates:
- **proxyjail-cli**: cli interface using clap library.
- **proxyjail-core**
- **proxyjail-ebpf**
- **proxyjail-runtime**
- **proxyjail-operator**


```mermaid
graph TD
    proxyjail-cli --> proxyjail-core
    proxyjail-cli --> proxyjail-ebpf
    proxyjail-cli --> proxyjail-runtime
    proxyjail-cli -.-> proxyjail-operator
    
    proxyjail-ebpf --> proxyjail-core
    proxyjail-runtime --> proxyjail-core
```


# proxyjail-cli

# proxyjail-core

# proxyjail-ebpf


# proxyjail-runtime


# proxyjail-operator

